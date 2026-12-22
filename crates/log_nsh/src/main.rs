//! Runs the Rust application directly on the machine's native backend:
//! `log_nsh <file>`. A debug build given `--widget-book` shows the kit's Widget Book instead.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(target_os = "linux")]
use nsh_platform_linux as platform;
#[cfg(target_os = "macos")]
use nsh_platform_macos as platform;
#[cfg(target_os = "windows")]
use nsh_platform_windows as platform;

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn main() -> impl std::process::Termination {
    log_nsh::diagnostics::logbuf::install();
    #[cfg(debug_assertions)]
    if std::env::args_os().nth(1).is_some_and(|a| a == "--widget-book") {
        return run(platform::Root::of::<log_nsh::kit::WidgetBook>(), "Widget Book");
    }
    log_nsh::set_open_path(std::env::args_os().nth(1).map(Into::into));
    run(platform::Root::of::<log_nsh::App>(), log_nsh::APP_NAME)
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn run(root: platform::Root, title: &str) -> impl std::process::Termination + use<> {
    platform::run_app(
        platform::AppSource::Rust(root),
        platform::AppOptions {
            title: title.to_owned(),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            app_id: "com.open.log".to_owned(),
            size: (1440, 900),
            ..Default::default()
        },
    )
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
compile_error!("Run this binary on macOS, Windows or Linux.");
