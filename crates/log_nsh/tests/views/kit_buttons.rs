//! The button-like builders of `kit/` (`icon_btn`, `bar_btn`, `text_btn`, `action_btn_state`,
//! `soft_toggle`) are thin wrappers around nsh-base `Button` / `Toggle` (ADR-0047, ticket 01): the
//! press, the keyboard focus and the state screen readers hear belong to the component, so none of
//! them puts `.on_press(` on a bare `view()`. A source scan: nothing here starts the app.

fn kit() -> String {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/kit");
    let mut files: Vec<_> = std::fs::read_dir(&dir).expect("read kit/").flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "rs")).collect();
    files.sort();
    files.iter().map(|p| std::fs::read_to_string(p).expect("read a kit file")).collect::<Vec<_>>().join("\n")
}

/// The text of `fn name` up to the next top-level `fn`/`}` at column 0.
fn body_of(src: &str, name: &str) -> String {
    let start = src.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("no fn {name}"));
    let rest = &src[start..];
    let end = rest.find("\n}\n").map_or(rest.len(), |i| i + 3);
    rest[..end].to_string()
}

#[test]
fn kit_buttons_render_nsh_base_components() {
    let src = kit();
    for (name, component) in [
        ("icon_btn_with", "button()"),
        ("bar_btn_with", "button()"),
        ("text_btn_with", "button()"),
        ("switch_component", "base_switch()"),
        ("checkbox_component", "base_checkbox()"),
        ("action_btn_state", "button()"),
        ("soft_toggle_base", "toggle()"),
    ] {
        let body = body_of(&src, name);
        assert!(body.contains(component), "{name} should render {component}");
    }
}

#[test]
fn no_kit_button_presses_a_bare_view() {
    let src = kit();
    for name in ["icon_btn_with", "bar_btn_with", "text_btn_with", "action_btn_state", "soft_toggle_base", "soft_toggle", "switch_component", "checkbox_component"] {
        let body = body_of(&src, name);
        // The one `.on_press(` / `.on_change(` is the component's own, after `button()` / `toggle()`.
        let first_press = body.find(".on_press(").or_else(|| body.find(".on_change("));
        let component = body.find("button()").or_else(|| body.find("toggle()")).or_else(|| body.find("base_switch()")).or_else(|| body.find("base_checkbox()"));
        if let Some(p) = first_press {
            let c = component.unwrap_or_else(|| panic!("{name} presses without a component"));
            assert!(c < p, "{name}: `.on_press(` comes before the component, so it is on a bare view");
        }
    }
}

#[test]
fn the_public_buttons_go_through_the_component_variants() {
    let src = kit();
    for (name, via) in [("icon_btn", "icon_btn_with("), ("bar_btn", "bar_btn_with("), ("text_btn", "text_btn_with(")] {
        assert!(body_of(&src, name).contains(via), "{name} should delegate to {via}");
    }
    // The popup variants say "has popup" and expanded, by the same component.
    for name in ["icon_btn_with", "bar_btn_with", "text_btn_with"] {
        let body = body_of(&src, name);
        assert!(body.contains(".has_popup(true)") && body.contains(".expanded("), "{name} should carry has_popup / expanded");
    }
}

/// `switch_btn` / `checkbox_btn` own the press; `*_in_row` leave the pointer to the row, so a click never toggles twice.
#[test]
fn switch_and_checkbox_are_components_and_never_double_toggle() {
    let src = kit();
    for name in ["switch_component", "checkbox_component"] {
        let body = body_of(&src, name);
        assert!(body.contains(".on_change("), "{name}: the component's change is the press");
        assert!(body.contains("PointerEvents::None"), "{name}: the in-row variant is inert to the pointer");
        assert!(!body.contains(".on_press("), "{name}: no press on a bare view");
    }
    for name in ["switch_in_row", "checkbox_in_row"] {
        assert!(body_of(&src, name).contains("true"), "{name} is the inert variant");
    }
    for name in ["switch_btn", "checkbox_btn"] {
        assert!(body_of(&src, name).contains("false"), "{name} owns the pointer press");
    }
}

/// No call site paints the bare look of a pressable switch any more.
#[test]
fn no_call_site_uses_a_bare_switch() {
    fn walk(dir: &std::path::Path, hits: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, hits);
            } else if p.extension().is_some_and(|x| x == "rs") && !p.components().any(|c| c.as_os_str() == "kit") {
                let s = std::fs::read_to_string(&p).unwrap();
                for (i, l) in s.lines().enumerate() {
                    let t = l.trim_start();
                    if t.starts_with("//") || t.contains("fn switch(") {
                        continue;
                    }
                    if t.contains(" switch(") || t.contains("(switch(") || t.contains(".child(switch(") {
                        hits.push(format!("{}:{}", p.display(), i + 1));
                    }
                }
            }
        }
    }
    let mut hits = Vec::new();
    walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut hits);
    assert!(hits.is_empty(), "bare switch( at {hits:?}");
}
