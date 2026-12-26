//! "Save as command" on a line typed in the Terminal (headless, over a
//! `FakeRemote`; tickets save-typed-lines): the command does what the line
//! did, in the folder where it was typed.

use crate::shell_remote::*;
use nsh_testing::Headless;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const API: &str = "/var/log/api/api.log";

/// The app on a Live Log Space of prod-2.
fn on_prod2(test: &str) -> (Headless, PathBuf, Arc<ShellRemote>) {
    let r = ShellRemote::new();
    r.fake.put(API, "2026-12-08 10:00:01.000 INFO api starting\n");
    let (mut app, root) = start_app(test, "liveWindow\t20\n", &r);
    follow(&mut app, API);
    (app, root, r)
}

/// My commands, as their file has them.
fn mine(root: &Path) -> String {
    std::fs::read_to_string(root.join("cfg/commands.toml")).unwrap_or_default()
}

#[test]
fn a_saved_line_runs_in_the_folder_it_was_typed_in() {
    let _serial = crate::serial();
    let (mut app, root, r) = on_prod2("terminal_save_folder");
    enter(&mut app, "!cd ~/app");
    until(&mut app, "the prompt says the folder", |a| has(a, "prod-2 ~/app ›"));
    run(&mut app, "!deploy staging", "ran: deploy staging");
    // Where the shell goes after does not matter.
    settle(&mut app, 700);
    enter(&mut app, "!cd /tmp");
    until(&mut app, "the prompt says the next folder", |a| has(a, "prod-2 /tmp ›"));

    // The console: `!cd ~/app`, its result, then the line.
    app.press("id:term-save-2").unwrap();
    settle(&mut app, 150);
    app.press("id:term-save-do").unwrap();
    until(&mut app, "saved", |_| mine(&root).contains("name = \"deploy\""));
    assert!(mine(&root).contains("run = \"cd ~/app && deploy staging\""), "{}", mine(&root));

    settle(&mut app, 700);
    enter(&mut app, "/deploy");
    until(&mut app, "it runs there", |_| r.ran("cd ~/app && deploy staging"));

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_line_that_ran_on_its_own_is_saved_as_typed() {
    let _serial = crate::serial();
    let (mut app, root, r) = on_prod2("terminal_save_own");
    enter(&mut app, "!cd /srv");
    until(&mut app, "the prompt says the folder", |a| has(a, "prod-2 /srv ›"));
    // No shell to be had: the line does not run in /srv.
    r.fake.set_down(true);
    r.fake.drop_shells();
    settle(&mut app, 100);
    run(&mut app, "!deploy staging", "Could not open a shell on prod-2 (Network is unreachable); this command runs on its own");
    r.fake.set_down(false);
    app.press("id:term-save-2").unwrap();
    settle(&mut app, 150);
    app.press("id:term-save-do").unwrap();
    until(&mut app, "saved", |_| mine(&root).contains("run = \"deploy staging\""));

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

/// Opens the row under the console's line `i`; its field has the focus.
fn open(app: &mut Headless, i: usize) {
    app.press(&format!("id:term-save-{i}")).unwrap();
    until(app, "the row", |a| shows(a, "id:term-save-form"));
    settle(app, 150);
}

fn name(app: &mut Headless, name: &str) {
    app.clear("id:term-save-name").unwrap();
    app.type_text("id:term-save-name", name).unwrap();
    settle(app, 50);
}

#[test]
fn a_line_is_named_and_saved_in_one_row() {
    let _serial = crate::serial();
    let (mut app, root, _r) = on_prod2("terminal_save_row");
    run(&mut app, "!./deploy.sh staging", "ran: ./deploy.sh staging");
    run(&mut app, "!echo two", "two");
    settle(&mut app, 700);
    // Lines: the first, its output, its result; the second at 3.
    open(&mut app, 0);
    assert_eq!(app.screen().input_text("id:term-save-name"), Ok(Some("deploy")));
    assert!(!shows(&app, "id:term-save-0") && !shows(&app, "id:term-save-3"), "one row at a time");

    // ---- Esc and × write nothing.
    app.press_key("escape").unwrap();
    until(&mut app, "closed by Esc", |a| !shows(a, "id:term-save-form") && shows(a, "id:term-save-3"));
    open(&mut app, 0);
    app.press("id:term-save-x").unwrap();
    until(&mut app, "closed by ×", |a| !shows(a, "id:term-save-form"));
    assert_eq!(mine(&root), "");

    // ---- A name that cannot be used is said in the row, which stays.
    open(&mut app, 0);
    for (bad, why) in [("a b", "A name is letters, digits, - and _"), ("", "A name is letters, digits, - and _"), ("help", "/help is already a command")] {
        name(&mut app, bad);
        app.press("id:term-save-do").unwrap();
        until(&mut app, why, |a| shows(a, "id:term-save-error") && has(a, why));
        assert_eq!(app.screen().input_text("id:term-save-name").unwrap().unwrap_or(""), bad);
        assert_eq!(count(&app, why), 1, "said once: {:?}", texts(&app));
    }
    assert_eq!(mine(&root), "");
    // So is a file that cannot be changed; it is left as it is.
    let file = root.join("cfg/commands.toml");
    std::fs::write(&file, "[[broken").unwrap();
    name(&mut app, "deploy");
    app.press("id:term-save-do").unwrap();
    until(&mut app, "the file is said", |a| shows(a, "id:term-save-error"));
    assert_eq!(mine(&root), "[[broken");
    std::fs::remove_file(&file).unwrap();
    app.press("id:term-save-x").unwrap();
    settle(&mut app, 700);

    // ---- Enter alone saves; the row's place says so, nothing else does, and no tab opens.
    open(&mut app, 0);
    app.submit("id:term-save-name").unwrap();
    until(&mut app, "saved", |a| has(a, "Saved. Type /deploy to run it."));
    assert!(mine(&root).contains("name = \"deploy\"") && mine(&root).contains("about = \"Saved from the Terminal\""), "{}", mine(&root));
    assert!(!shows(&app, "id:term-save-form"));
    assert_eq!(texts(&app).iter().filter(|t| t.contains("Saved")).count(), 1, "{:?}", texts(&app));
    assert!(shows(&app, "id:terminal"), "still in the Terminal");

    // ---- The row's Undo.
    app.press("id:term-saved-undo").unwrap();
    until(&mut app, "undone", |a| !shows(a, "id:term-saved") && shows(a, "id:term-save-0"));
    assert!(!mine(&root).contains("deploy"), "{}", mine(&root));

    // ---- ⌘Z, from the prompt the focus went to.
    open(&mut app, 0);
    app.submit("id:term-save-name").unwrap();
    until(&mut app, "saved again", |a| has(a, "Saved. Type /deploy to run it."));
    settle(&mut app, 100);
    app.press_key("mod+z").unwrap();
    until(&mut app, "undone by ⌘Z", |a| !shows(a, "id:term-saved"));
    assert!(!mine(&root).contains("deploy"), "{}", mine(&root));

    // ---- A name that is taken: the next free one. The row's Undo leaves the other command.
    for n in ["deploy", "deploy-2"] {
        open(&mut app, 0);
        assert_eq!(app.screen().input_text("id:term-save-name"), Ok(Some(n)));
        app.submit("id:term-save-name").unwrap();
        until(&mut app, n, |a| has(a, &format!("Saved. Type /{n} to run it.")));
        // Another line's row, so that this line can be saved again.
        open(&mut app, 3);
        app.press_key("escape").unwrap();
        settle(&mut app, 150);
    }
    open(&mut app, 0);
    app.submit("id:term-save-name").unwrap();
    until(&mut app, "the third", |a| shows(a, "id:term-saved-undo"));
    app.press("id:term-saved-undo").unwrap();
    until(&mut app, "the third gone", |a| !shows(a, "id:term-saved"));
    let left = mine(&root);
    assert!(left.contains("\"deploy\"") && left.contains("\"deploy-2\"") && !left.contains("\"deploy-3\""), "{left}");

    // ---- Edit opens its tab; /clear closes the row.
    open(&mut app, 0);
    app.submit("id:term-save-name").unwrap();
    until(&mut app, "saved to edit", |a| shows(a, "id:term-saved-edit"));
    enter(&mut app, "/clear");
    assert!(!shows(&app, "id:term-saved"), "{:?}", texts(&app));
    run(&mut app, "!uptime", "ran: uptime");
    open(&mut app, 0);
    app.submit("id:term-save-name").unwrap();
    until(&mut app, "saved to edit", |a| shows(a, "id:term-saved-edit"));
    app.press("id:term-saved-edit").unwrap();
    until(&mut app, "the command's tab", |a| texts(a).iter().any(|t| t == "/uptime"));

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn only_lines_worth_saving_offer_it() {
    let _serial = crate::serial();
    let (mut app, root, r) = on_prod2("terminal_save_which");
    enter(&mut app, "!cd /srv");
    until(&mut app, "the prompt says the folder", |a| has(a, "prod-2 /srv ›"));
    settle(&mut app, 700);
    assert!(shows(&app, "id:term-lines") && !shows(&app, "id:term-save-0"), "a folder change");
    enter(&mut app, "/clear");
    run(&mut app, "!false", "exit 1");
    assert!(shows(&app, "id:term-save-0"), "grep ends with 1 when it finds nothing");
    settle(&mut app, 700);
    enter(&mut app, "/clear");
    run(&mut app, "!nosuch -x", "exit 127");
    settle(&mut app, 700);
    assert!(has(&app, "!nosuch -x") && !shows(&app, "id:term-save-0"), "{:?}", texts(&app));
    drop(r);

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_row_stays_with_its_line_as_old_lines_go() {
    let _serial = crate::serial();
    let (mut app, root, _r) = on_prod2("terminal_save_moved");
    // The console keeps 10,000 lines: the ones of this go as the next ones come.
    run(&mut app, "!echo first", "first");
    settle(&mut app, 700);
    open(&mut app, 0);
    name(&mut app, "mine");
    enter(&mut app, "!flood 3");
    until(&mut app, "the flood ended", |a| !shows(a, "id:term-stop"));
    settle(&mut app, 900);
    // The line itself went: so did its row, and the lines there offer it again.
    assert!(!shows(&app, "id:term-save-form"), "{:?}", texts(&app));
    assert!(!mine(&root).contains("mine"));
    run(&mut app, "!echo last", "last");
    settle(&mut app, 900);
    let i = (0..10_010).rev().find(|i| shows(&app, &format!("id:term-save-{i}"))).expect("the last line offers it");
    open(&mut app, i);
    name(&mut app, "kept");
    // Each line said now moves the others up.
    run(&mut app, "!echo more", "more");
    settle(&mut app, 900);
    assert_eq!(app.screen().input_text("id:term-save-name"), Ok(Some("kept")));
    app.submit("id:term-save-name").unwrap();
    until(&mut app, "saved", |a| has(a, "Saved. Type /kept to run it."));
    assert!(mine(&root).contains("run = \"echo last\""), "{}", mine(&root));

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn lines_above_are_saved_with_it() {
    let _serial = crate::serial();
    let (mut app, root, r) = on_prod2("terminal_save_above");
    // Where each `!` line is in the console is told by its × or link: the texts say what is taken.
    enter(&mut app, "!cd ~/app");
    until(&mut app, "the prompt says the folder", |a| has(a, "prod-2 ~/app ›"));
    settle(&mut app, 700);
    enter(&mut app, "/clear");
    run(&mut app, "!make first", "ran: make first");
    enter(&mut app, "!export TAG=v2.4");
    until(&mut app, "exported", |a| !shows(a, "id:term-stop") && !has(a, "running…"));
    run(&mut app, "!uptime", "ran: uptime");
    run(&mut app, "!false", "exit 1");
    run(&mut app, "!sleepy &", "ran: sleepy &");
    enter(&mut app, "!cd .");
    until(&mut app, "the folder stays", |a| !shows(a, "id:term-stop") && !has(a, "running…"));
    run(&mut app, "!deploy staging", "ran: deploy staging");
    settle(&mut app, 700);

    let last = (0..60).rev().find(|i| shows(&app, &format!("id:term-save-{i}"))).expect("the last line offers it");
    open(&mut app, last);
    let taken = |a: &Headless| (0..60).filter(|i| shows(a, &format!("id:term-save-out-{i}"))).collect::<Vec<usize>>();
    assert_eq!(taken(&app), Vec::<usize>::new());
    name(&mut app, "ship");

    // uptime, over the folder change, the one in the background and the failed one; export; make first.
    for n in 1..=3 {
        app.press("id:term-save-add").unwrap();
        until(&mut app, "one more", |a| taken(a).len() == n);
        assert_eq!(app.screen().input_text("id:term-save-name"), Ok(Some("ship")), "the name stays");
    }
    // None left: a press adds nothing.
    let _ = app.press("id:term-save-add");
    settle(&mut app, 100);
    let three = taken(&app);
    assert_eq!(three.len(), 3);
    // uptime is left out.
    app.hover(&format!("id:term-save-out-{}", three[2])).unwrap();
    until(&mut app, "a × given a tip shows it", |a| texts(a).iter().any(|t| t == "Leave this line out"));
    app.press(&format!("id:term-save-out-{}", three[2])).unwrap();
    until(&mut app, "left out", |a| taken(a) == three[..2]);

    // Enter, from the field that kept the focus.
    app.press_key("enter").unwrap();
    until(&mut app, "saved", |a| has(a, "Saved. Type /ship to run it."));
    assert!(mine(&root).contains("run = \"cd ~/app && make first && export TAG=v2.4 && deploy staging\""), "{}", mine(&root));
    assert_eq!(taken(&app), Vec::<usize>::new());
    enter(&mut app, "/ship");
    until(&mut app, "it runs as one", |_| r.ran("cd ~/app && make first && export TAG=v2.4 && deploy staging"));

    // ---- A line that was stopped, as `tail -f` always is, takes the ones above it too.
    settle(&mut app, 700);
    enter(&mut app, "/clear");
    run(&mut app, "!uptime", "ran: uptime");
    enter(&mut app, "!tail -f /var/log/x");
    until(&mut app, "the tail runs", |a| shows(a, "id:term-stop") && r.ran("tail -f /var/log/x"));
    app.press("id:term-stop").unwrap();
    until(&mut app, "stopped", |a| !shows(a, "id:term-stop"));
    settle(&mut app, 300);
    let last = (0..60).rev().find(|i| shows(&app, &format!("id:term-save-{i}"))).expect("a stopped line offers it");
    open(&mut app, last);
    app.press("id:term-save-add").unwrap();
    until(&mut app, "uptime taken", |a| taken(a).len() == 1);
    app.press_key("escape").unwrap();
    until(&mut app, "nothing taken any more", |a| taken(a).is_empty() && !shows(a, "id:term-save-form"));

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

/// Saves the console's line `i` under the name offered.
fn save(app: &mut Headless, i: usize) {
    open(app, i);
    app.submit("id:term-save-name").unwrap();
    until(app, "saved", |a| shows(a, "id:term-saved"));
}

/// How often the Device was given `cmd`.
fn times(r: &ShellRemote, cmd: &str) -> usize {
    r.fake.ran.lock().unwrap().iter().filter(|c| *c == cmd).count()
}

#[test]
fn a_saved_line_runs_the_text_that_was_typed() {
    let _serial = crate::serial();
    let (mut app, root, r) = on_prod2("terminal_save_text");
    // From the home folder, where nothing stands before the line: a path, a `!` of the shell's, braces.
    for (typed, name) in [
        ("/usr/bin/tool -u api", "tool"),
        ("! probe -q ERROR", "probe"),
        ("look {} \\;", "look"),
        ("stash show stash@{1}", "stash"),
        ("told {device} ${user} {print}", "told"),
        ("raw \\{1}", "raw"),
    ] {
        enter(&mut app, "/clear");
        enter(&mut app, &format!("!{typed}"));
        until(&mut app, typed, |a| times(&r, typed) == 1 && !shows(a, "id:term-stop") && !has(a, "running…"));
        settle(&mut app, 700);
        save(&mut app, 0);
        enter(&mut app, &format!("/{name}"));
        until(&mut app, &format!("/{name} runs `{typed}`: {}", mine(&root)), |a| times(&r, typed) == 2 && !shows(a, "id:term-stop"));
        settle(&mut app, 700);
    }
    // In a folder: the end of the line stays.
    enter(&mut app, "!cd ~/app");
    until(&mut app, "the prompt says the folder", |a| has(a, "prod-2 ~/app ›"));
    settle(&mut app, 700);
    enter(&mut app, "/clear");
    run(&mut app, "!seek {} \\;", "ran: seek {} \\;");
    settle(&mut app, 700);
    save(&mut app, 0);
    enter(&mut app, "/seek");
    until(&mut app, "it runs there", |_| r.ran("cd ~/app && seek {} \\;"));

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn saving_never_replaces_a_command() {
    let _serial = crate::serial();
    let (mut app, root, _r) = on_prod2("terminal_save_replace");
    run(&mut app, "!./deploy.sh staging", "ran: ./deploy.sh staging");
    settle(&mut app, 700);
    let file = root.join("cfg/commands.toml");

    // ---- One entry the app refuses: none of the file's commands is loaded.
    let refused = "[[command]]\nname = \"deploy\"\nrun = \"./mine.sh\"\n\n[[command]]\nname = \"x\"\nrun = \"y\"\ntypes = [\"fax\"]\n";
    std::fs::write(&file, refused).unwrap();
    settle(&mut app, 2500);
    open(&mut app, 0);
    for n in ["deploy", "other"] {
        name(&mut app, n);
        app.press("id:term-save-do").unwrap();
        until(&mut app, "the file is said", |a| shows(a, "id:term-save-error"));
        assert!(texts(&app).iter().any(|t| t.contains("fax")), "{:?}", texts(&app));
        assert_eq!(mine(&root), refused);
        assert!(shows(&app, "id:term-save-form"));
    }

    // ---- Changed outside just now, after the row offered its name.
    std::fs::write(&file, "").unwrap();
    settle(&mut app, 2500);
    name(&mut app, "deploy");
    let theirs = "[[command]]\nname = \"deploy\"\nrun = \"./mine.sh\"\n";
    std::fs::write(&file, theirs).unwrap();
    app.press("id:term-save-do").unwrap();
    until(&mut app, "the name is taken", |a| has(a, "/deploy is already a command"));
    assert_eq!(mine(&root), theirs);

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn undo_in_the_row_is_not_undone_by_an_older_change() {
    let _serial = crate::serial();
    let r = ShellRemote::new();
    r.fake.put(API, "2026-12-08 10:00:01.000 INFO api starting\n");
    let (mut app, root) = start_app_with("terminal_save_undo", "liveWindow\t20\n", "[[command]]\nname = \"other\"\nrun = \"true\"\n", &r);
    follow(&mut app, API);
    run(&mut app, "!./deploy.sh staging", "ran: ./deploy.sh staging");
    settle(&mut app, 700);
    save(&mut app, 0);
    // Another command goes, then the saved one by the row's Undo.
    app.press("id:dock-commands").unwrap();
    settle(&mut app, 200);
    app.right_click("id:cmds-row-other").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Delete").unwrap();
    until(&mut app, "deleted", |_| !mine(&root).contains("other"));
    app.press("id:term-saved-undo").unwrap();
    until(&mut app, "undone", |a| !shows(a, "id:term-saved"));
    settle(&mut app, 100);
    // ⌘Z brings back the other one, and only it.
    app.press("id:undo").unwrap();
    settle(&mut app, 200);
    assert!(mine(&root).contains("\"other\"") && !mine(&root).contains("deploy"), "{}", mine(&root));
    assert!(!shows(&app, "id:term-saved"));

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_focus_goes_to_the_name_and_back_to_the_prompt() {
    let _serial = crate::serial();
    let r = ShellRemote::new();
    r.fake.put(API, "2026-12-08 10:00:01.000 INFO api starting\n");
    let noise = "[[command]]\nname = \"noise\"\nrun = \"flood 3\"\nkey = \"ctrl+shift+9\"\n";
    let (mut app, root) = start_app_with("terminal_save_focus", "liveWindow\t20\n", noise, &r);
    follow(&mut app, API);
    run(&mut app, "!./deploy.sh staging", "ran: ./deploy.sh staging");
    settle(&mut app, 700);
    // The whole name is selected: a key takes its place.
    open(&mut app, 0);
    app.press_key("x").unwrap();
    settle(&mut app, 50);
    assert_eq!(app.screen().input_text("id:term-save-name"), Ok(Some("x")));
    app.press_key("escape").unwrap();
    until(&mut app, "closed", |a| !shows(a, "id:term-save-form"));

    // Clear of the console's menu closes the row: Enter is the prompt's again.
    app.type_text("id:term-input", "!echo one").unwrap();
    open(&mut app, 0);
    app.right_click("id:term-console").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Clear  ⌃L").unwrap();
    until(&mut app, "cleared", |a| !shows(a, "id:term-save-form"));
    settle(&mut app, 100);
    app.press_key("enter").unwrap();
    until(&mut app, "the prompt had the focus", |_| r.ran("echo one"));
    until(&mut app, "it ended", |a| !shows(a, "id:term-stop"));
    settle(&mut app, 700);

    // So does the line going, as others come.
    enter(&mut app, "/clear");
    run(&mut app, "!echo two", "two");
    settle(&mut app, 700);
    app.type_text("id:term-input", "!echo three").unwrap();
    open(&mut app, 0);
    app.press_key("ctrl+shift+9").unwrap();
    until(&mut app, "its line went", |a| !shows(a, "id:term-save-form") && !shows(a, "id:term-stop"));
    settle(&mut app, 900);
    app.press_key("enter").unwrap();
    until(&mut app, "the prompt had the focus again", |_| r.ran("echo three"));

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_folder_that_is_gone_is_not_saved() {
    let _serial = crate::serial();
    let (mut app, root, r) = on_prod2("terminal_save_gone");
    enter(&mut app, "!cd /tmp/x");
    until(&mut app, "the prompt says the folder", |a| has(a, "prod-2 /tmp/x ›"));
    settle(&mut app, 700);
    r.fake.gone.lock().unwrap().insert("/tmp/x".to_string());
    enter(&mut app, "!exit");
    until(&mut app, "the shell ended", |a| !shows(a, "id:term-stop") && !has(a, "running…"));
    settle(&mut app, 700);
    enter(&mut app, "/clear");
    run(&mut app, "!uptime", "ran: uptime");
    settle(&mut app, 700);
    let i = (0..9).find(|i| shows(&app, &format!("id:term-save-{i}"))).expect("the line offers it");
    save(&mut app, i);
    assert!(mine(&root).contains("run = \"uptime\""), "{}", mine(&root));

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}
