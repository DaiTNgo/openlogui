//! A command's file is the truth (headless, `nsh-testing`; commands-redesign 07 and 08): what another
//! program writes is never undone by an open or a closed tab, of two Sets' commands of one name the one
//! chosen is the one changed, and ⌘Z takes back a rename, an option, a copy and a move with their tab.

use crate::command_dialogs::{Setup, key, menu_of, press, read, settle, setup, shows, texts, type_in, value};
use nsh_testing::Headless;

const OUTSIDE: &str = "[[command]]\nname = \"deploy\"\nrun = \"./new.sh\"\n";

fn undo(app: &mut Headless) {
    press(app, "undo");
    settle(app, 200);
}

fn close(app: &mut Headless, name: &str) {
    press(app, &format!("close-tab-page-command-{name}"));
}

/// Rename… of the dock's row `from`.
fn rename(app: &mut Headless, from: &str, to: &str) {
    menu_of(app, &format!("cmds-row-{from}"), "Rename…");
    type_in(app, "cmd-rename-name", to);
    press(app, "cmd-rename-save");
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

#[test]
fn what_another_program_wrote_stays() {
    let _serial = crate::serial();
    let Setup { mut app, root, cfg, .. } = setup("outside");
    let mine = cfg.join("commands.toml");

    // Its tab closed, its script changed outside: Rename… and opening it again take the file's.
    press(&mut app, "cmds-row-deploy");
    assert_eq!(value(&app, "cmd-script"), "./deploy.sh");
    close(&mut app, "deploy");
    std::fs::write(&mine, OUTSIDE).unwrap();
    rename(&mut app, "deploy", "ship");
    assert!(read(&mine).contains("name = \"ship\"") && read(&mine).contains("./new.sh"), "{}", read(&mine));
    press(&mut app, "cmds-row-ship");
    assert_eq!(value(&app, "cmd-script"), "./new.sh");

    // ⌘Z gives the name back, to the tab too; what was typed since stays.
    type_in(&mut app, "cmd-script", "./newer.sh");
    undo(&mut app);
    assert!(read(&mine).contains("name = \"deploy\"") && read(&mine).contains("./newer.sh"), "{}", read(&mine));
    assert!(shows(&app, "id:close-tab-page-command-deploy") && !shows(&app, "id:close-tab-page-command-ship"), "{:?}", texts(&app));

    // An open tab follows the file.
    std::fs::write(&mine, OUTSIDE.replace("new.sh", "third.sh")).unwrap();
    settle(&mut app, 2500);
    assert_eq!(value(&app, "cmd-script"), "./third.sh");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_option_saves_the_text_that_could_not_be_written() {
    let _serial = crate::serial();
    let Setup { mut app, root, cfg, .. } = setup("unsaved");
    let mine = cfg.join("commands.toml");
    press(&mut app, "cmds-row-deploy");
    std::fs::write(&mine, "[[command]\nbroken").unwrap();
    type_in(&mut app, "cmd-script", "./typed.sh");
    // Written a moment after the last key.
    settle(&mut app, 400);
    assert!(shows(&app, "id:cmd-bad"), "{:?}", texts(&app));
    std::fs::write(&mine, OUTSIDE).unwrap();
    settle(&mut app, 2500);
    assert!(shows(&app, "id:cmd-bad") && value(&app, "cmd-script") == "./typed.sh", "not written yet: still said");

    menu_of(&mut app, "cmds-row-deploy", "Ask before running");
    assert!(read(&mine).contains("./typed.sh") && read(&mine).contains("ask = true"), "{}", read(&mine));
    assert!(!shows(&app, "id:cmd-bad"));

    // ⌘Z takes back the option alone.
    undo(&mut app);
    assert!(read(&mine).contains("./typed.sh") && !read(&mine).contains("ask"), "{}", read(&mine));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn of_two_commands_of_one_name_the_chosen_one_changes() {
    let _serial = crate::serial();
    let Setup { mut app, root, proj, cfg } = setup("twins");
    let mine = cfg.join("commands.toml");
    let project = proj.join(".logviewer/commands.toml");
    let both = "[[command]]\nname = \"smoke\"\nrun = \"echo mine\"\n";
    std::fs::write(&mine, both).unwrap();
    settle(&mut app, 2500);
    let shared = read(&project);
    std::fs::write(cfg.join("pinned-commands.txt"), "").unwrap();
    // Only one Set unfolded: one row called smoke.
    let project_set = format!("cmds-set-{}", proj.file_name().unwrap().to_string_lossy());
    press(&mut app, "cmds-set-Mine");
    menu_of(&mut app, "cmds-row-smoke", "Pin to the Terminal");
    press(&mut app, "cmds-row-smoke");
    assert_eq!(value(&app, "cmd-script"), "true");
    close(&mut app, "smoke");
    press(&mut app, &project_set);
    press(&mut app, "cmds-set-Mine");

    // The hidden one opens with its own script, though the other was open before; and in its open tab.
    press(&mut app, "cmds-row-smoke");
    assert_eq!(value(&app, "cmd-script"), "echo mine");

    // New Set… moves it, not the Project's; one ⌘Z takes back both, and the tab goes back with it.
    menu_of(&mut app, "cmds-row-smoke", "Move to Set > New Set…");
    type_in(&mut app, "cmds-set-name", "release");
    press(&mut app, "cmds-set-create");
    let release = cfg.join("command-sets/release.toml");
    assert!(read(&release).contains("echo mine") && !read(&mine).contains("smoke"), "{}", read(&release));
    assert_eq!(read(&project), shared);
    assert!(has(&app, "release"), "{:?}", texts(&app));
    undo(&mut app);
    assert!(!release.exists() && read(&mine) == both, "{}", read(&mine));
    assert_eq!(value(&app, "cmd-script"), "echo mine");

    // Renamed, the Project's keeps its pin.
    rename(&mut app, "smoke", "mine-smoke");
    assert!(read(&mine).contains("mine-smoke") && read(&project) == shared);
    assert_eq!(read(&cfg.join("pinned-commands.txt")), "smoke\n");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn undo_of_a_copy_closes_its_tab_and_of_a_move_brings_it_back() {
    let _serial = crate::serial();
    let Setup { mut app, root, cfg, .. } = setup("undo");
    let mine = cfg.join("commands.toml");
    let before = read(&mine);
    menu_of(&mut app, "cmds-row-deploy", "Duplicate");
    assert!(shows(&app, "id:close-tab-page-command-deploy-copy"), "{:?}", texts(&app));
    undo(&mut app);
    assert!(read(&mine) == before && !shows(&app, "id:close-tab-page-command-deploy-copy"), "{}", read(&mine));

    press(&mut app, "cmds-row-deploy");
    menu_of(&mut app, "cmds-row-deploy", "Move to Set > ops");
    assert!(read(&cfg.join("command-sets/ops.toml")).contains("deploy"));
    undo(&mut app);
    assert_eq!(read(&mine), before);
    type_in(&mut app, "cmd-script", "./again.sh");
    settle(&mut app, 400);
    assert!(read(&mine).contains("./again.sh") && !read(&cfg.join("command-sets/ops.toml")).contains("deploy"));

    // New Command then Rename: ⌘Z twice leaves no tab.
    press(&mut app, "cmds-new");
    type_in(&mut app, "cmds-new-script", "uptime");
    press(&mut app, "cmds-new-create");
    rename(&mut app, "uptime", "up");
    assert!(shows(&app, "id:close-tab-page-command-up"));
    key(&mut app, "escape");
    undo(&mut app);
    key(&mut app, "mod+z");
    assert!(!read(&mine).contains("uptime") && !shows(&app, "id:close-tab-page-command-up") && !shows(&app, "id:close-tab-page-command-uptime"), "{}\n{:?}", read(&mine), texts(&app));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn edit_set_keeps_what_others_wrote_and_makes_no_file_again() {
    let _serial = crate::serial();
    let Setup { mut app, root, proj, cfg } = setup("edit_set");
    let ops = cfg.join("command-sets/ops.toml");
    menu_of(&mut app, "cmds-set-ops", "Edit Set…");
    let here = format!("\"{}\"", proj.display());
    std::fs::write(&ops, read(&ops).replace(&here, &format!("{here}, \"/srv/other\""))).unwrap();
    press(&mut app, "cmds-set-dev-prod-2");
    press(&mut app, "cmds-set-save");
    assert!(read(&ops).contains("/srv/other") && read(&ops).contains("prod-2"), "{}", read(&ops));

    menu_of(&mut app, "cmds-set-ops", "Edit Set…");
    std::fs::remove_file(&ops).unwrap();
    press(&mut app, "cmds-set-dev-prod-2");
    press(&mut app, "cmds-set-save");
    assert!(!ops.exists() && shows(&app, "id:cmds-set-error") && shows(&app, "id:cmds-set-dialog"), "{:?}", texts(&app));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_new_command_never_replaces_one() {
    let _serial = crate::serial();
    let Setup { mut app, root, cfg, .. } = setup("new_replaces");
    let mine = cfg.join("commands.toml");
    // Written outside just before Create: the name is taken.
    press(&mut app, "cmds-new");
    type_in(&mut app, "cmds-new-script", "uptime");
    let theirs = "[[command]]\nname = \"uptime\"\nrun = \"./mine.sh\"\n";
    std::fs::write(&mine, theirs).unwrap();
    press(&mut app, "cmds-new-create");
    assert_eq!(read(&mine), theirs);
    assert!(shows(&app, "id:cmds-new-dialog") && shows(&app, "id:cmds-new-name-error"), "{:?}", texts(&app));
    // One entry the app refuses: none is loaded, and nothing is written.
    let refused = format!("{theirs}types = [\"fax\"]\n");
    std::fs::write(&mine, &refused).unwrap();
    settle(&mut app, 2500);
    press(&mut app, "cmds-new-create");
    assert_eq!(read(&mine), refused);
    assert!(shows(&app, "id:cmds-new-dialog") && texts(&app).iter().any(|t| t.contains("fax")), "{:?}", texts(&app));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_file_that_cannot_be_read_is_never_written() {
    let _serial = crate::serial();
    let Setup { mut app, root, cfg, .. } = setup("unreadable");
    let mine = cfg.join("commands.toml");
    menu_of(&mut app, "cmds-row-deploy", "Delete");
    assert!(!shows(&app, "id:cmds-row-deploy"), "{:?}", texts(&app));

    // Saved outside as Latin-1: the dock says why the Set is empty.
    let theirs = b"[[command]]\nname = \"deploy\"\nabout = \"caf\xe9\"\nrun = \"./new.sh\"\n";
    std::fs::write(&mine, theirs).unwrap();
    settle(&mut app, 2500);
    assert!(texts(&app).iter().any(|t| t.contains("cannot be read")), "{:?}", texts(&app));

    // ⌘Z of the Delete does not write its older text over it.
    undo(&mut app);
    assert_eq!(std::fs::read(&mine).unwrap(), theirs);

    // Nor does a new command, which says why.
    press(&mut app, "cmds-new");
    type_in(&mut app, "cmds-new-script", "uptime");
    press(&mut app, "cmds-new-create");
    assert_eq!(std::fs::read(&mine).unwrap(), theirs);
    assert!(shows(&app, "id:cmds-new-dialog"), "{:?}", texts(&app));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn text_in_braces_stays_text_as_the_form_is_edited() {
    let _serial = crate::serial();
    let Setup { mut app, root, cfg, .. } = setup("braces");
    let mine = cfg.join("commands.toml");
    press(&mut app, "cmds-row-deploy");
    type_in(&mut app, "cmd-script", "cd ~/app && { ./deploy.sh ${TAG} stash@\\{1} \\{print} || true; }");
    type_in(&mut app, "cmd-about", "ships it");
    // Written a moment after the last key.
    settle(&mut app, 400);
    assert!(read(&mine).contains("ships it") && !read(&mine).contains("args"), "{}", read(&mine));
    assert!(!shows(&app, "id:cmd-vars"), "{:?}", texts(&app));
    // A value added in the group is asked.
    type_in(&mut app, "cmd-script", "cd ~/app && { ./deploy.sh {env} || true; }");
    // Written a moment after the last key.
    settle(&mut app, 400);
    assert!(read(&mine).contains("args = \"<env>\"") && shows(&app, "id:cmd-var-env"), "{}", read(&mine));

    let _ = std::fs::remove_dir_all(&root);
}
