//! `log_mcp --root <folder> [--root <folder> …]`: arguments only; the server
//! is in the library.

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: log_mcp --root <folder> [--root <folder> …] [--devices]\nThe server reads log files under the --root folders only, and with --devices on saved SSH and ADB Devices.";

/// The `--root` folders, and whether `--devices` is given.
fn roots_of(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<(Vec<PathBuf>, bool), String> {
    let mut roots = Vec::new();
    let mut devices = false;
    while let Some(arg) = args.next() {
        if arg == "--devices" {
            devices = true;
        } else if arg == "--root" {
            roots.push(PathBuf::from(args.next().ok_or("--root needs a folder")?));
        } else if let Some(folder) = arg.to_str().and_then(|a| a.strip_prefix("--root=")) {
            roots.push(PathBuf::from(folder));
        } else {
            return Err(format!("unknown argument {}", arg.to_string_lossy()));
        }
    }
    if roots.is_empty() && !devices {
        return Err("no --root given".into());
    }
    Ok((roots, devices))
}

#[tokio::main]
async fn main() -> ExitCode {
    // The default target is stderr.
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let (roots, devices) = match roots_of(std::env::args_os().skip(1)).and_then(|(r, devices)| Ok((log_mcp::Roots::new(r)?, devices))) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("log_mcp: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match log_mcp::serve(roots, devices).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("log_mcp: {e}");
            ExitCode::FAILURE
        }
    }
}
