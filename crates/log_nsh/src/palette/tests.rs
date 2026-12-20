use super::*;
use serde_json::Value;

#[test]
fn every_word_must_be_in_the_name_and_letters_are_not_picked_one_by_one() {
    let w = words_of("go TIME");
    let (mask, first) = hits("Navigate: Go to Time…", &w).unwrap();
    assert_eq!(first, 10);
    assert!(mask[10] && mask[11] && mask[16] && !mask[12]);
    assert!(hits("Workspace: Open Files…", &words_of("wrap")).is_none());
    assert!(hits("Navigate: Next Error", &words_of("err")).is_some());
}

#[test]
fn a_command_is_available_only_where_the_tab_offers_it() {
    let cmd = |id: &'static str, log_only| Command { log_only, ..Command::window(id, "G", "T", |_| {}) };
    let settings = Here { shown: true, ..Here::default() };
    let log = Here { shown: true, in_log: true, ..Here::default() };
    let live = Here { shown: true, in_log: true, live: true, term: false, log_terminal: false };
    let device = Here { shown: true, in_log: true, live: true, term: true, log_terminal: false };
    assert_eq!(settings.allows(&cmd("workspace.open", false)), Ok(()));
    assert_eq!(settings.allows(&cmd("marker.add", true)), Err("only in a log tab"));
    assert_eq!(log.allows(&cmd("marker.add", true)), Ok(()));
    assert_eq!(log.allows(&cmd("navigate.next_break", true)), Err("only in a Live Log Space"));
    assert_eq!(live.allows(&cmd("navigate.next_break", true)), Ok(()));
    let term = cmd("terminal./smoke", true);
    assert_eq!(live.allows(&term), Err("needs a Terminal (a Live Log Space that follows a Device)"));
    assert_eq!(device.allows(&term), Ok(()));
    assert!(device.allows(&cmd("command_palette.toggle", false)).is_err());
    // The builtins: the palette's own toggle is never listed.
    assert!(crate::shell::registry::all().iter().filter(|c| device.allows(c).is_err()).all(|c| c.id == "command_palette.toggle"));
}

/// An agent changes the Scope as the user does (on a View, with `args`),
/// and has no Command at all for Saved Scopes (main-view-scope 5.5).
#[test]
fn agents_can_change_the_scope_but_have_no_command_for_saved_scopes() {
    let all = crate::shell::registry::all();
    let scope: Vec<&str> = all.iter().filter(|c| c.id.starts_with("scope.")).map(|c| &*c.id).collect();
    assert_eq!(scope, ["scope.set", "scope.set_text", "scope.show_all", "scope.clear_all", "scope.drop_held"]);
    for id in ["scope.set", "scope.set_text"] {
        let c = all.iter().find(|c| c.id == id).unwrap();
        assert!(!c.args.is_empty() && !c.palette, "{id} takes `args` and is for agents");
    }
    assert!(all.iter().all(|c| !c.id.contains("saved")), "no Command for Saved Scopes");
}

/// An Agent Tab in the background runs the Commands on a View; those on
/// the window only where they show.
#[test]
fn a_view_in_the_background_runs_only_commands_on_a_view() {
    let hidden = Here { shown: false, in_log: true, live: true, term: false, log_terminal: false };
    let on_view = Command { log_only: true, ..Command::view("navigate.next_error", "Navigate", "Next Error", |_| Ok(Value::Null)) };
    let on_window = Command { log_only: true, ..Command::window("panel.filter", "Panel", "Filter", |_| {}) };
    let shared = Command::shared("sidebar.toggle_right", "Dock", "Right Sidebar", |_| {});
    assert_eq!(hidden.allows(&on_view), Ok(()));
    assert_eq!(hidden.allows(&on_window), Err(crate::palette::ctx::OFF_SCREEN));
    assert_eq!(hidden.allows(&shared), Ok(()));
    let shown = Here { shown: true, ..hidden };
    assert!([on_view, on_window, shared].iter().all(|c| shown.allows(c).is_ok()));
    // The builtins on a View: every Navigate Command.
    for c in crate::shell::registry::all().iter().filter(|c| c.group == "Navigate") {
        assert_eq!(c.scope, Scope::View, "{}", c.id);
    }
}

#[test]
fn shortcuts_read_as_the_tooltips_write_them() {
    // Apple HIG: ⌃⌥⇧⌘ whatever the order of the stroke, ↩ Return, ⎋ Esc.
    let mac = Platform::MacOs;
    assert_eq!(shortcut_label("mod+alt+1", mac), "⌥⌘1");
    assert_eq!(shortcut_label("ctrl+g", mac), "⌃G");
    assert_eq!(shortcut_label("mod+shift+o", mac), "⇧⌘O");
    assert_eq!(shortcut_label("mod+,", mac), "⌘,");
    assert_eq!(shortcut_label("shift+enter", mac), "⇧↩");
    assert_eq!(shortcut_label("escape", mac), "⎋");
    assert_eq!(shortcut_label("mod+up", mac), "⌘↑");
    assert_eq!(shortcut_label("shift+mod+c", mac), "⇧⌘C");
    let s = keymap::Shortcut::parse("cmd-alt-b").unwrap();
    assert_eq!(stroke_of(&s), "mod+alt+b");
}

#[test]
fn shortcuts_read_as_windows_and_linux_write_them() {
    for p in [Platform::Windows, Platform::Linux] {
        assert_eq!(shortcut_label("mod+alt+1", p), "Ctrl+Alt+1");
        assert_eq!(shortcut_label("ctrl+g", p), "Ctrl+G");
        assert_eq!(shortcut_label("mod+shift+o", p), "Ctrl+Shift+O");
        assert_eq!(shortcut_label("mod+,", p), "Ctrl+,");
        assert_eq!(shortcut_label("mod+.", p), "Ctrl+.");
        assert_eq!(shortcut_label("shift+enter", p), "Shift+Enter");
        assert_eq!(shortcut_label("escape", p), "Esc");
        assert_eq!(shortcut_label("mod+plus", p), "Ctrl+=");
        // Ctrl, Alt, Shift whatever the order of the stroke.
        assert_eq!(shortcut_label("shift+alt+mod+b", p), "Ctrl+Alt+Shift+B");
        assert_eq!(shortcut_label("ctrl+`", p), "Ctrl+`");
        let label = shortcut_label("mod+ctrl+alt+shift+tab", p);
        assert!(!label.contains(['⌘', '⌥', '⇧', '⌃', "Win", "Super"]));
    }
}
