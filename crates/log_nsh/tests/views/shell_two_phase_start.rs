//! The window's first build comes BEFORE `set_tokens` lands (it is an action), so for a moment `tokens()` is nsh's
//! default theme, which has none of the app's own tokens. A component reading `theme().ghost()` (an app token) must
//! build then without panicking, with the built-in log_nsh value, and show the chosen Theme's once it lands.

use log_core::zed_theme::LOG_NSH_LIGHT;
use log_nsh::kit::tokens::AppTheme;
use log_nsh::kit::{themes, tokens};
use nsh_base::theme;
use nsh_core::element::Root;
use nsh_core::element::desktop::window as app_window;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{ColorScheme, Environment, Idiom, Os};
use nsh_core::prelude::*;
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::time::Duration;

/// Reads an app token and a shadcn one in a binding; asks for another Theme after 300 ms.
#[component]
fn TwoPhase() -> impl IntoElement {
    set_timeout(Duration::from_millis(300), move || {
        let family = themes::Catalog::load(None).family("Ayu").cloned().expect("Ayu is built in");
        tokens::apply(family.default_tokens());
    });
    app_window().id("main").content(move || {
        view().test_id("probe").size_full().bg(move || theme().ghost()).text_color(move || theme().foreground)
    })
}

fn ground(app: &Headless) -> u32 {
    app.screen().view_style("id:probe").unwrap().expect("the probe shows").background_color.expect("a ground") >> 8
}

fn rgb(c: AdaptiveColor) -> u32 {
    u32::from(nsh_core::color::Rgba::from(c.light)) >> 8
}

#[test]
fn an_app_token_reads_before_the_theme_lands_and_follows_it_after() {
    let _serial = crate::serial();
    let mut config = EngineConfig::new(Root::of::<TwoPhase>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, color_scheme: ColorScheme::Light, ..Environment::default() };
    config.viewport = Size { width: Points(400.0), height: Points(300.0) };
    config.environment.window = config.viewport;
    // Phase 1: no `set_tokens` yet. `start` builds the component; a panic in a binding would fail here or in `ground`.
    let mut app = Headless::start(config).unwrap();
    // The first frame, well before the 300 ms the component waits to ask for another Theme.
    app.wait(Duration::from_millis(60)).unwrap();
    let builtin = rgb(themes::builtin_tokens().color("ghost").unwrap());
    assert_eq!(ground(&app), builtin, "before a Theme lands the app token is the built-in log_nsh one");
    // Phase 2: the Theme lands, the binding runs again.
    app.wait(Duration::from_millis(900)).unwrap();
    let ayu = themes::Catalog::load(None).family("Ayu").cloned().unwrap().default_tokens();
    assert_eq!(ground(&app), rgb(ayu.color("ghost").unwrap()), "after it lands the app token is the chosen Theme's");
    assert_ne!(ground(&app), builtin, "and it differs, so the test saw the change");
    let _ = LOG_NSH_LIGHT;
}
