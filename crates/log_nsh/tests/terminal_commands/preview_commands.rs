//! Terminal Commands in the Preview Tab (ADR-0056, `.scratch/preview-tab/issues/04`): a click looks,
//! typing, a rename or a run keeps.

use super::command_dialogs::{Setup, setup};
use log_core::device::{self, FakeRemote};
use nsh_testing::Headless;
use std::sync::Arc;
use std::time::Duration;

const NAMES: [&str; 5] = ["deploy", "smoke", "one", "two", "uno"];

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn count(app: &Headless, sel: &str) -> usize {
    app.screen().count(sel).unwrap_or(0)
}

/// The open Commands tabs, in the order of `NAMES`, and the one in the Preview Tab.
fn is(app: &Headless, want: &[&str], looked: Option<&str>) {
    let open: Vec<&str> = NAMES.into_iter().filter(|n| count(app, &format!("id:tab-page-command-{n}")) > 0).collect();
    let on: Vec<&str> = NAMES.into_iter().filter(|n| count(app, &format!("label:/{n} · Command — preview")) > 0).collect();
    assert_eq!((open, on), (want.to_vec(), looked.into_iter().collect()), "{:?}", app.screen().texts());
}

fn click(app: &mut Headless, id: &str) {
    // Longer than a double click.
    settle(app, 700);
    app.press(&format!("id:{id}")).unwrap();
    settle(app, 400);
}

fn script(app: &Headless) -> String {
    app.screen().input_text("id:cmd-script").unwrap().unwrap_or_default().to_string()
}

#[test]
fn a_click_looks_at_a_command_and_work_or_a_run_keeps_it() {
    let _serial = crate::serial();
    let fake = FakeRemote::new();
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);
    let Setup { mut app, root, cfg, .. } = setup("preview");
    let mine = cfg.join("commands.toml");
    std::fs::write(&mine, "[[command]]\nname = \"one\"\nrun = \"echo one\"\n\n[[command]]\nname = \"two\"\nrun = \"echo two\"\n").unwrap();
    settle(&mut app, 2500);

    for n in ["one", "two", "smoke"] {
        click(&mut app, &format!("cmds-row-{n}"));
        is(&app, &[n], Some(n));
    }
    click(&mut app, "cmds-row-one");
    assert_eq!(script(&app), "echo one");

    // One letter: written, and the tab stays beside the next one.
    app.type_text("id:cmd-script", "X").unwrap();
    settle(&mut app, 100);
    click(&mut app, "cmds-row-two");
    is(&app, &["one", "two"], Some("two"));
    settle(&mut app, 800);
    assert!(std::fs::read_to_string(&mine).unwrap().contains("echo oneX"));

    // Renamed: the tab follows the name, kept.
    app.press("id:cmd-more").unwrap();
    settle(&mut app, 200);
    app.choose_menu_item("Rename…").unwrap();
    settle(&mut app, 300);
    app.clear("id:cmd-rename-name").unwrap();
    app.type_text("id:cmd-rename-name", "uno").unwrap();
    app.press("id:cmd-rename-save").unwrap();
    settle(&mut app, 400);
    is(&app, &["one", "uno"], None);

    // A double click runs it in the Preview Tab's place, kept with what it printed.
    click(&mut app, "cmds-row-smoke");
    is(&app, &["smoke", "one", "uno"], Some("smoke"));
    settle(&mut app, 700);
    app.press("id:cmds-row-smoke").unwrap();
    app.press("id:cmds-row-smoke").unwrap();
    settle(&mut app, 600);
    is(&app, &["smoke", "one", "uno"], None);
    click(&mut app, "cmds-row-one");
    is(&app, &["smoke", "one", "uno"], None);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn two_sets_commands_of_one_name_share_the_preview() {
    let _serial = crate::serial();
    device::set_remote(FakeRemote::new() as Arc<dyn device::Remote>);
    let Setup { mut app, root, cfg, proj } = setup("preview_same");
    std::fs::write(cfg.join("command-sets/ops.toml"), format!("projects = [\"{}\"]\n\n[[command]]\nname = \"deploy\"\nrun = \"echo ops\"\n", proj.display())).unwrap();
    settle(&mut app, 2500);
    // Both rows have the name's id: the first, then the second.
    let rows = app.screen().count("id:cmds-row-deploy").unwrap();
    assert_eq!(rows, 2, "{:?}", app.screen().texts());
    let mut seen = Vec::new();
    for i in 0..2 {
        settle(&mut app, 700);
        app.press(&format!("id:cmds-row-deploy >> nth={i}")).unwrap();
        settle(&mut app, 400);
        is(&app, &["deploy"], Some("deploy"));
        seen.push(script(&app));
    }
    seen.sort();
    assert_eq!(seen, ["./deploy.sh", "echo ops"]);
    let _ = std::fs::remove_dir_all(&root);
}
