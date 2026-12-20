//! The button-like builders of `kit.rs` (`icon_btn`, `bar_btn`, `text_btn`, `action_btn_state`,
//! `soft_toggle`) are thin wrappers around nsh-base `Button` / `Toggle` (ADR-0047, ticket 01): the
//! press, the keyboard focus and the state screen readers hear belong to the component, so none of
//! them puts `.on_press(` on a bare `view()`. A source scan: nothing here starts the app.

fn kit() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/kit.rs")).expect("read kit.rs")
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
        ("icon_btn", "button()"),
        ("bar_btn", "button()"),
        ("text_btn", "button()"),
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
    for name in ["icon_btn", "bar_btn", "text_btn", "action_btn_state", "soft_toggle_base", "soft_toggle"] {
        let body = body_of(&src, name);
        // The one `.on_press(` / `.on_change(` is the component's own, after `button()` / `toggle()`.
        let first_press = body.find(".on_press(").or_else(|| body.find(".on_change("));
        let component = body.find("button()").or_else(|| body.find("toggle()"));
        if let Some(p) = first_press {
            let c = component.unwrap_or_else(|| panic!("{name} presses without a component"));
            assert!(c < p, "{name}: `.on_press(` comes before the component, so it is on a bare view");
        }
    }
}
