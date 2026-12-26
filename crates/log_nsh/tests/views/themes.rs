//! Themes (headless, `nsh-testing`): Settings › Appearance, the theme list
//! with its preview and Esc, the choice kept across a restart, and a theme
//! file of the user's. The tests share this binary's config folder, so they
//! run one at a time.

use log_core::zed_theme::{LOG_NSH_LIGHT, bundled};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{ColorScheme, Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn dir() -> PathBuf {
    std::env::temp_dir().join(format!("log_nsh_themes_{}", std::process::id()))
}

fn app() -> Headless {
    app_in(ColorScheme::Light)
}

/// The app with the OS showing `os`.
fn app_in(os: ColorScheme) -> Headless {
    let d = dir();
    std::fs::create_dir_all(d.join("logs")).unwrap();
    let log = d.join("logs/app.log");
    std::fs::write(&log, "2026-12-07 10:05:13.002 ERROR boom\n").unwrap();
    // SAFETY: the tests of this binary run one at a time (ONE_AT_A_TIME) and all set the same values.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", d.join("config")) };
    log_nsh::set_open_path(Some(log));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, color_scheme: os, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(1500)).unwrap();
    app
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

/// The ground of the Settings page, as `0xRRGGBB`.
fn page_bg(app: &Headless) -> u32 {
    let s = app.screen().view_style("id:page").unwrap().expect("the Settings page shows");
    s.background_color.expect("a ground") >> 8
}

/// What the Zed theme of that name maps to: the built-in nsh files were generated from it
/// (`tests/views/kit_themes_gen.rs`), so what the window shows must be the same.
fn zed_of(name: &str) -> log_core::zed_theme::Tokens {
    bundled().into_iter().find(|t| t.name == name).unwrap().tokens
}

fn bg_of(name: &str) -> u32 {
    zed_of(name).BG
}

fn open_appearance(app: &mut Headless) {
    app.press("id:settings").unwrap();
    settle(app, 300);
    app.press("id:set-page-look").unwrap();
    settle(app, 300);
}

#[test]
fn preview_esc_choose_and_keep_across_restart() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let _ = std::fs::remove_dir_all(dir().join("config"));
    let mut app = app();
    open_appearance(&mut app);
    assert!(texts(&app).iter().any(|t| t == "log_nsh Light"), "{:?}", texts(&app));
    assert_eq!(page_bg(&app), LOG_NSH_LIGHT.BG);

    // The list opens on log_nsh Light; moving down previews the next theme, Esc goes back.
    app.press("id:set-theme").unwrap();
    settle(&mut app, 300);
    assert!(app.screen().count("id:theme-picker").unwrap() == 1);
    // The bundled themes' license notice is at the end of the list.
    assert_eq!(app.screen().count("id:theme-license").unwrap(), 1);
    // The list has room on screen: a row of it is seen whole.
    let picker = app.screen().layout("id:theme-picker").unwrap().unwrap();
    let row = app.screen().layout("id:theme-one").unwrap().expect("the One family is listed");
    assert!(!row.clipped && row.bounds.size.height.0 > 20.0, "the One row shows: {row:?} in {picker:?}");
    app.press_key("down").unwrap();
    settle(&mut app, 300);
    assert_ne!(page_bg(&app), LOG_NSH_LIGHT.BG, "a preview shows");
    app.press_key("escape").unwrap();
    settle(&mut app, 300);
    assert_eq!(app.screen().count("id:theme-picker").unwrap(), 0);
    assert_eq!(page_bg(&app), LOG_NSH_LIGHT.BG, "Esc puts log_nsh Light back");

    // Filtering then Enter keeps the One family. The list keeps its size as it
    // filters: the foot and the bottom edge stay put (ticket 21).
    app.press("id:set-theme").unwrap();
    settle(&mut app, 300);
    let before = app.screen().layout("id:theme-picker").unwrap().unwrap().bounds;
    app.type_text("id:theme-input", "one light").unwrap();
    settle(&mut app, 200);
    let after = app.screen().layout("id:theme-picker").unwrap().unwrap().bounds;
    assert_eq!(before, after, "the theme list keeps one size while typing");
    app.type_text("id:theme-input", " nothing like this").unwrap();
    settle(&mut app, 200);
    assert_eq!(app.screen().count("id:theme-none").unwrap(), 1);
    assert_eq!(app.screen().layout("id:theme-picker").unwrap().unwrap().bounds, before, "and with no theme matching");
    app.clear("id:theme-input").unwrap();
    app.type_text("id:theme-input", "one light").unwrap();
    settle(&mut app, 200);
    app.submit("id:theme-input").unwrap();
    settle(&mut app, 400);
    // The OS is light and Appearance is System: the family shows its light variant.
    assert_eq!(page_bg(&app), bg_of("One Light"));
    assert!(texts(&app).iter().any(|t| t == "One"), "{:?}", texts(&app));
    let kept = std::fs::read_to_string(dir().join("config/settings.tsv")).unwrap();
    assert!(kept.contains("theme\tOne\n") || kept.contains("theme\tOne\r"), "{kept}");
    // Forced Dark: the dark variant; on it the list's names are in its light text, not black.
    app.press("id:set-appearance-dark").unwrap();
    settle(&mut app, 400);
    assert_eq!(page_bg(&app), bg_of("One Dark"));
    app.press("id:set-theme").unwrap();
    settle(&mut app, 300);
    let fg = zed_of("One Dark").FG;
    let name = app.screen().span_style("id:theme-ayu >> text:Ayu").unwrap();
    assert_eq!(name.color, nsh_core::Color::from(nsh_core::color::rgb(fg)), "the name of a theme reads on a dark theme");
    app.press_key("escape").unwrap();
    settle(&mut app, 300);
    drop(app);

    // A restart opens with One and Dark.
    let mut app = self::app();
    open_appearance(&mut app);
    assert_eq!(page_bg(&app), bg_of("One Dark"));
    // Picking the default theme puts log_nsh Light back (Appearance stays Dark, which log_nsh, a light-only family, ignores).
    assert!(app.press("id:reset-theme").is_err(), "a list of themes has no reset");
    app.press("id:set-theme").unwrap();
    settle(&mut app, 300);
    app.type_text("id:theme-input", "log_nsh").unwrap();
    settle(&mut app, 300);
    app.press("id:theme-log_nsh").unwrap();
    settle(&mut app, 400);
    assert_eq!(page_bg(&app), LOG_NSH_LIGHT.BG);
}

#[test]
fn a_user_theme_file_shows_and_a_broken_one_is_reported() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let _ = std::fs::remove_dir_all(dir().join("config"));
    let themes = dir().join("config/themes");
    std::fs::create_dir_all(&themes).unwrap();
    std::fs::write(
        themes.join("mine.json"),
        r##"{"name":"Mine","themes":[{"name":"Mine Night","appearance":"dark","style":{"editor.background":"#101418ff","text":"#e0e0e0ff"}}]}"##,
    )
    .unwrap();
    // A file in nsh's own format works too: its own `dark` half, the rest nsh's default theme.
    std::fs::write(
        themes.join("nshmine.json"),
        r##"{"name":"NshMine","appearances":"dark","cssVars":{"dark":{"background":"#102030","foreground":"#eeeeee"}}}"##,
    )
    .unwrap();
    std::fs::write(themes.join("broken.json"), "{ nope").unwrap();
    // The chosen theme is gone: log_nsh Light shows, and the app says so.
    std::fs::write(dir().join("config/settings.tsv"), "theme\tGone Theme\n").unwrap();
    let mut app = app();
    settle(&mut app, 300);
    assert!(texts(&app).iter().any(|t| t.contains("“Gone Theme” not found")), "{:?}", texts(&app));
    open_appearance(&mut app);
    assert_eq!(app.screen().count("id:theme-gone").unwrap(), 1);
    assert_eq!(page_bg(&app), LOG_NSH_LIGHT.BG);
    assert_eq!(app.screen().count("id:theme-file-error").unwrap(), 1);
    assert!(texts(&app).iter().any(|t| t.starts_with("broken.json could not be read")), "{:?}", texts(&app));

    app.press("id:set-theme").unwrap();
    settle(&mut app, 300);
    assert_eq!(app.screen().count("id:theme-mine").unwrap(), 1);
    app.press("id:theme-mine").unwrap();
    settle(&mut app, 400);
    assert_eq!(page_bg(&app), 0x101418);
    app.press("id:set-theme").unwrap();
    settle(&mut app, 300);
    assert_eq!(app.screen().count("id:theme-nshmine").unwrap(), 1, "an nsh theme file is listed");
    app.press("id:theme-nshmine").unwrap();
    settle(&mut app, 400);
    assert_eq!(page_bg(&app), 0x102030, "and shows as it is");
}

fn flip_os(app: &mut Headless, os: ColorScheme) {
    app.set_environment("os flip", |e| e.color_scheme = os).unwrap();
    settle(app, 500);
}

fn kept_settings() -> String {
    std::fs::read_to_string(dir().join("config/settings.tsv")).unwrap_or_default()
}

fn fresh(settings: &str) {
    let _ = std::fs::remove_dir_all(dir().join("config"));
    std::fs::create_dir_all(dir().join("config")).unwrap();
    std::fs::write(dir().join("config/settings.tsv"), settings).unwrap();
}

/// System (the default) follows the OS: One Light, then One Dark when the OS flips and back,
/// live, the Main View rows and the Settings page with it.
#[test]
fn system_follows_the_os_flip() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    fresh("theme\tOne\n");
    let mut app = app_in(ColorScheme::Light);
    open_appearance(&mut app);
    assert_eq!(page_bg(&app), bg_of("One Light"));
    flip_os(&mut app, ColorScheme::Dark);
    assert_eq!(page_bg(&app), bg_of("One Dark"), "the OS went dark: One Dark");
    flip_os(&mut app, ColorScheme::Light);
    assert_eq!(page_bg(&app), bg_of("One Light"));
}

/// Light or Dark ignores the OS flip; going back to System follows the OS again.
#[test]
fn forced_light_and_dark_ignore_the_os() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    fresh("theme\tOne\nappearance\tlight\n");
    let mut app = app_in(ColorScheme::Dark);
    open_appearance(&mut app);
    assert_eq!(page_bg(&app), bg_of("One Light"), "Light with a dark OS");
    flip_os(&mut app, ColorScheme::Light);
    flip_os(&mut app, ColorScheme::Dark);
    assert_eq!(page_bg(&app), bg_of("One Light"), "the OS flips change nothing");
    app.press("id:set-appearance-dark").unwrap();
    settle(&mut app, 400);
    assert_eq!(page_bg(&app), bg_of("One Dark"));
    flip_os(&mut app, ColorScheme::Light);
    assert_eq!(page_bg(&app), bg_of("One Dark"), "Dark with a light OS");
    app.press("id:set-appearance-system").unwrap();
    settle(&mut app, 400);
    assert_eq!(page_bg(&app), bg_of("One Light"), "System follows the OS (light) again");
}

/// A family with one appearance only (log_nsh: light only) shows its variant in both and says so.
#[test]
fn a_one_variant_family_fills_both_halves() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    fresh("");
    let mut app = app_in(ColorScheme::Dark);
    open_appearance(&mut app);
    assert_eq!(page_bg(&app), LOG_NSH_LIGHT.BG, "log_nsh Light under a dark OS");
    assert!(texts(&app).iter().any(|t| t == "Light only"), "{:?}", texts(&app));
    flip_os(&mut app, ColorScheme::Light);
    assert_eq!(page_bg(&app), LOG_NSH_LIGHT.BG);
}

/// An old single theme name migrates to its family (Appearance stays System), and the choices survive a restart.
#[test]
fn the_old_setting_migrates_and_the_choice_survives_a_restart() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    fresh("theme\tOne Dark\n");
    let mut app = app_in(ColorScheme::Light);
    open_appearance(&mut app);
    assert_eq!(page_bg(&app), bg_of("One Light"), "One Dark became the One family: System shows the light variant under a light OS");
    let kept = kept_settings();
    assert!(kept.contains("theme\tOne") && !kept.contains("One Dark"), "{kept}");
    app.press("id:set-appearance-dark").unwrap();
    settle(&mut app, 400);
    assert!(kept_settings().contains("appearance\tdark"), "{}", kept_settings());
    drop(app);
    let mut app = self::app_in(ColorScheme::Light);
    open_appearance(&mut app);
    assert_eq!(page_bg(&app), bg_of("One Dark"), "Dark kept across the restart, whatever the OS");
}

/// A Theme with one side only is that side for the whole app, the OS and the Appearance setting whatever they are:
/// what the system draws (a window's title bar) goes with it. The file's other half would show if it were not.
#[test]
fn a_one_sided_theme_sets_the_appearance() {
    let _serial = crate::serial();
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    fresh("theme\tDay\n");
    let themes = dir().join("config/themes");
    std::fs::create_dir_all(&themes).unwrap();
    std::fs::write(
        themes.join("day.json"),
        r##"{"name":"Day","appearances":"light","cssVars":{"light":{"background":"#f0f1f2","foreground":"#101010"},"dark":{"background":"#010203","foreground":"#eeeeee"}}}"##,
    )
    .unwrap();
    let mut app = app_in(ColorScheme::Dark);
    open_appearance(&mut app);
    assert_eq!(page_bg(&app), 0xf0f1f2, "from the start, under a dark OS");
    app.press("id:set-appearance-dark").unwrap();
    settle(&mut app, 400);
    assert_eq!(page_bg(&app), 0xf0f1f2, "and with Appearance on Dark");
    // A family with both sides follows the setting again.
    app.press("id:set-theme").unwrap();
    settle(&mut app, 300);
    app.press("id:theme-one").unwrap();
    settle(&mut app, 400);
    assert_eq!(page_bg(&app), bg_of("One Dark"), "One has a dark side: the setting counts");
    app.press("id:set-appearance-system").unwrap();
    settle(&mut app, 400);
    flip_os(&mut app, ColorScheme::Light);
    assert_eq!(page_bg(&app), bg_of("One Light"));
}
