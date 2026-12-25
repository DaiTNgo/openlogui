//! What is typed in a command's Script is written a moment after the last key, not at each one, and
//! before anything needs its file (headless, `nsh-testing`; ticket 05 of `.scratch/effect-listeners`).
//! Run right after the last key is in `commands.rs`, which has a Device to run on.

use crate::command_dialogs::{Setup, menu_of, press, read, settle, setup, type_in, value};
use log_nsh::diagnostics::probe::take_spans;

/// Longer than the app waits after the last key.
const WRITTEN: u64 = 500;

#[test]
fn ten_keys_in_a_row_write_the_file_once() {
    let _serial = crate::serial();
    let Setup { mut app, root, cfg, .. } = setup("ten_keys");
    let mine = cfg.join("commands.toml");
    press(&mut app, "cmds-row-deploy");
    app.clear("id:cmd-script").unwrap();
    settle(&mut app, WRITTEN);
    take_spans();
    app.type_text("id:cmd-script", "./ship.sh1").unwrap();
    settle(&mut app, WRITTEN);
    let spans = take_spans();
    let runs = |name: &str| spans.iter().filter(|s| s.0 == name).count();
    assert_eq!((runs("commands.key_put"), runs("commands.key_reload")), (1, 1), "{spans:?}");
    assert!(read(&mine).contains("run = \"./ship.sh1\""), "{}", read(&mine));
    assert_eq!(value(&app, "cmd-script"), "./ship.sh1");

    // Written once: nothing is left for the tab's close to write.
    press(&mut app, "close-tab-page-command-deploy");
    assert!(take_spans().iter().all(|s| s.0 != "commands.key_put"));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn closing_the_tab_right_after_the_last_key_loses_nothing() {
    let _serial = crate::serial();
    let Setup { mut app, root, cfg, .. } = setup("close_now");
    let mine = cfg.join("commands.toml");
    press(&mut app, "cmds-row-deploy");
    app.clear("id:cmd-script").unwrap();
    app.type_text("id:cmd-script", "./last.sh").unwrap();
    app.press("id:close-tab-page-command-deploy").unwrap();
    assert!(read(&mine).contains("./last.sh"), "{}", read(&mine));

    // Its timer finds nothing to write; the tab opens again with what was typed.
    settle(&mut app, WRITTEN);
    press(&mut app, "cmds-row-deploy");
    assert_eq!(value(&app, "cmd-script"), "./last.sh");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn undo_right_after_typing_takes_back_its_own_change_only() {
    let _serial = crate::serial();
    let Setup { mut app, root, cfg, .. } = setup("undo_typed");
    let mine = cfg.join("commands.toml");
    press(&mut app, "cmds-row-deploy");

    // The option goes back; the text typed since stays, in the file and in the form.
    menu_of(&mut app, "cmds-row-deploy", "Ask before running");
    assert!(read(&mine).contains("ask = true"), "{}", read(&mine));
    app.clear("id:cmd-script").unwrap();
    app.type_text("id:cmd-script", "./typed.sh").unwrap();
    app.press("id:undo").unwrap();
    settle(&mut app, WRITTEN);
    assert!(read(&mine).contains("./typed.sh") && !read(&mine).contains("ask"), "{}", read(&mine));
    assert_eq!(value(&app, "cmd-script"), "./typed.sh");

    // Deleted right after the last key, it comes back as typed, and the waiting write does not bring it back before.
    app.clear("id:cmd-script").unwrap();
    app.type_text("id:cmd-script", "./gone.sh").unwrap();
    menu_of(&mut app, "cmds-row-deploy", "Delete");
    settle(&mut app, WRITTEN);
    assert!(!read(&mine).contains("deploy"), "{}", read(&mine));
    press(&mut app, "undo");
    assert!(read(&mine).contains("./gone.sh"), "{}", read(&mine));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn what_was_typed_wins_and_the_rest_of_a_file_changed_outside_stays() {
    let _serial = crate::serial();
    let Setup { mut app, root, cfg, .. } = setup("typed_wins");
    let mine = cfg.join("commands.toml");
    press(&mut app, "cmds-row-deploy");
    std::fs::write(&mine, "# by hand\n[[command]]\nname = \"deploy\"\nrun = \"./outside.sh\"\n\n[[command]]\nname = \"other\"\nrun = \"true\"\n").unwrap();
    type_in(&mut app, "cmd-script", "./typed.sh");
    // Past the look at the files every two seconds, too.
    settle(&mut app, 2500);
    let text = read(&mine);
    assert!(text.contains("# by hand") && text.contains("name = \"other\"") && text.contains("./typed.sh") && !text.contains("./outside.sh"), "{text}");
    assert_eq!(value(&app, "cmd-script"), "./typed.sh");

    let _ = std::fs::remove_dir_all(&root);
}
