//! The controls of `kit/` are nsh-base components (`Button` / `Toggle`, `Switch`, `Checkbox`; ADR-0047): the press,
//! the keyboard focus and the state screen readers hear belong to the component, so none of them puts a press on a
//! bare `view()`. A source scan: nothing here starts the app.

fn kit(file: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/kit").join(file);
    std::fs::read_to_string(&path).expect("read a kit file")
}

/// The text of the block that `head` opens, up to the `}` in the same column.
fn block<'a>(src: &'a str, head: &str) -> &'a str {
    let at = src.find(head).unwrap_or_else(|| panic!("no {head}"));
    let line = src[..at].rfind('\n').map_or(0, |i| i + 1);
    let indent: String = src[line..].chars().take_while(|c| *c == ' ').collect();
    let rest = &src[at..];
    let end = format!("\n{indent}}}\n");
    &rest[..rest.find(&end).map_or(rest.len(), |i| i + end.len())]
}

#[test]
fn kit_controls_render_nsh_base_components() {
    let (buttons, controls) = (kit("buttons.rs"), kit("controls.rs"));
    for (src, name, component) in [
        (&buttons, "fn build(", "toggle()"),
        (&buttons, "fn build(", "button()"),
        (&controls, "fn switch_component(", "base_switch()"),
        (&controls, "fn checkbox_component(", "base_checkbox()"),
    ] {
        assert!(block(src, name).contains(component), "{name} should render {component}");
    }
}

#[test]
fn no_kit_control_presses_a_bare_view() {
    let (buttons, controls) = (kit("buttons.rs"), kit("controls.rs"));
    for (src, name, components) in [
        (&buttons, "fn build(", &["toggle()", "button()"][..]),
        (&controls, "fn switch_component(", &["base_switch()"][..]),
        (&controls, "fn checkbox_component(", &["base_checkbox()"][..]),
    ] {
        let body = block(src, name);
        let component = components.iter().filter_map(|c| body.find(c)).min().unwrap_or_else(|| panic!("{name} has no component"));
        for press in [".on_press(", ".on_change("] {
            if let Some(p) = body.find(press) {
                assert!(component < p, "{name}: `{press}` comes before the component, so it is on a bare view");
            }
        }
    }
    // A menu's trigger is the look alone: the `Menu` adds the press.
    assert!(!block(&buttons, "fn face(").contains(".on_press("), "face has no press of its own");
}

#[test]
fn every_button_ends_in_the_one_build() {
    let src = kit("buttons.rs");
    for (name, via) in [
        ("fn btn(", "new_btn("),
        ("fn ibtn(", "new_btn("),
        ("fn link_btn(", "btn(label, id)"),
        ("fn more_btn(", "ibtn("),
        ("fn chevron_btn(", "ibtn("),
        ("fn on_press(", "self.build("),
        ("fn on_press_at(", "self.build("),
    ] {
        assert!(block(&src, name).contains(via), "{name} should go through {via}");
    }
    // A button that opens a popup says "has popup" and expanded, by the same component.
    let build = block(&src, "fn build(");
    assert!(build.contains(".has_popup(true)") && build.contains(".expanded("), "build should carry has_popup / expanded");
}

/// Without a label the component owns the press. With one the row takes the pointer and the component is inert to
/// it, so a click never toggles twice.
#[test]
fn switch_and_checkbox_are_components_and_never_double_toggle() {
    let src = kit("controls.rs");
    for name in ["fn switch_component(", "fn checkbox_component("] {
        let body = block(&src, name);
        assert!(body.contains(".on_change("), "{name}: the component's change is the press");
        assert!(body.contains("PointerEvents::None"), "{name}: in a row it is inert to the pointer");
        assert!(!body.contains(".on_press("), "{name}: no press on a bare view");
    }
    let row = block(&src, "fn labelled_control(");
    assert!(row.contains(".on_press(") && row.contains(".focusable(false)"), "the row takes the pointer, not the Tab key");
    for (kind, component) in [("impl Switch {", "switch_component("), ("impl Checkbox {", "checkbox_component(")] {
        let body = block(&src, kind);
        assert_eq!(body.matches(component).count(), 2, "{kind} with a label and alone");
        assert!(body.contains("labelled_control("), "{kind}: a label makes the row");
        assert!(body.contains("None, true, "), "{kind}: in the row, no id of its own and inert");
        assert!(body.contains("Some(&self.id), false, "), "{kind}: alone, it has the id and the pointer");
    }
}

/// Whether `code` reaches the nsh-base `switch`, by its path or by importing it.
fn takes_the_bare_switch(code: &str) -> bool {
    let names_switch = |items: &str| items.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|w| w == "switch") || items.contains('*');
    code.contains("nsh_base::switch") || code.split("use nsh_base::").skip(1).any(|rest| names_switch(rest.split(';').next().unwrap_or(rest)))
}

/// No feature builds a switch without the kit's look: `kit::switch(..)` is the one to use.
#[test]
fn no_call_site_uses_a_bare_switch() {
    fn walk(dir: &std::path::Path, hits: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, hits);
            } else if p.extension().is_some_and(|x| x == "rs") && !p.components().any(|c| c.as_os_str() == "kit") {
                let s = std::fs::read_to_string(&p).unwrap();
                let code: String = s.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
                if takes_the_bare_switch(&code) {
                    hits.push(p.display().to_string());
                }
            }
        }
    }
    assert!(takes_the_bare_switch("use nsh_base::{theme,\n    switch};") && takes_the_bare_switch("nsh_base::switch().checked(on)"));
    assert!(!takes_the_bare_switch("use nsh_base::{theme, switch_thumb};\ncrate::kit::switch(name, id)"));
    let mut hits = Vec::new();
    walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut hits);
    assert!(hits.is_empty(), "nsh-base switch in {hits:?}: use kit::switch");
}
