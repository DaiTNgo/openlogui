//! The `adb` program: found (design decision 2), run only to start a server
//! when none answers and to pair (decision 3). Blocking calls: run them off
//! the UI thread (`spawn_blocking`).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Where to look, read from the environment once (or made up in tests).
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// The ADB program setting; empty means "find it".
    pub setting: Option<PathBuf>,
    pub android_home: Option<PathBuf>,
    pub android_sdk_root: Option<PathBuf>,
    pub home: Option<PathBuf>,
    /// Windows `%LOCALAPPDATA%`.
    pub local_app_data: Option<PathBuf>,
    pub path_var: Option<std::ffi::OsString>,
    pub os: Os,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Os {
    #[default]
    MacOs,
    Windows,
    Linux,
}

impl Os {
    pub fn current() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::MacOs
        } else {
            Os::Linux
        }
    }

    fn exe(self) -> &'static str {
        if self == Os::Windows { "adb.exe" } else { "adb" }
    }
}

impl Places {
    pub fn from_env(setting: Option<PathBuf>) -> Places {
        let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        Places {
            setting: setting.filter(|p| !p.as_os_str().is_empty()),
            android_home: var("ANDROID_HOME"),
            android_sdk_root: var("ANDROID_SDK_ROOT"),
            home: crate::fs_util::home_dir(),
            local_app_data: var("LOCALAPPDATA"),
            path_var: std::env::var_os("PATH"),
            os: Os::current(),
        }
    }
}

/// Every place to try, in order.
pub fn candidates(p: &Places) -> Vec<PathBuf> {
    let exe = p.os.exe();
    let mut out = Vec::new();
    if let Some(s) = &p.setting {
        out.push(s.clone());
    }
    for sdk in [&p.android_home, &p.android_sdk_root].into_iter().flatten() {
        out.push(sdk.join("platform-tools").join(exe));
    }
    match p.os {
        Os::MacOs => {
            if let Some(h) = &p.home {
                out.push(h.join("Library/Android/sdk/platform-tools").join(exe));
            }
        }
        Os::Windows => {
            if let Some(l) = &p.local_app_data {
                out.push(l.join("Android").join("Sdk").join("platform-tools").join(exe));
            }
        }
        Os::Linux => {
            if let Some(h) = &p.home {
                out.push(h.join("Android/Sdk/platform-tools").join(exe));
            }
        }
    }
    if p.os == Os::MacOs {
        out.push(PathBuf::from("/opt/homebrew/bin").join(exe));
        out.push(PathBuf::from("/usr/local/bin").join(exe));
    }
    if let Some(path) = &p.path_var {
        for dir in std::env::split_paths(path) {
            out.push(dir.join(exe));
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(p.clone()));
    out
}

/// What `adb version` says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramVersion {
    /// `1.0.41`.
    pub text: String,
    /// The protocol number the server answers to `host:version` (41).
    pub protocol: u32,
    /// The platform-tools release (`Version 37.0.0-…` → 37), when printed.
    pub tools_major: Option<u32>,
}

pub fn parse_version(out: &str) -> Option<ProgramVersion> {
    let line = out.lines().find(|l| l.starts_with("Android Debug Bridge version "))?;
    let text = line.trim_start_matches("Android Debug Bridge version ").trim().to_string();
    let protocol = text.rsplit('.').next()?.parse().ok()?;
    let tools_major = out
        .lines()
        .find_map(|l| l.trim().strip_prefix("Version "))
        .and_then(|v| v.split(['.', '-']).next()?.parse().ok());
    Some(ProgramVersion { text, protocol, tools_major })
}

/// A found program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub path: PathBuf,
    pub version: ProgramVersion,
}

/// The first candidate that answers `adb version`; `run` runs it (a fake in
/// tests).
pub fn find_with(p: &Places, run: &dyn Fn(&Path) -> Option<String>) -> Option<Program> {
    candidates(p).into_iter().find_map(|path| {
        if !path.is_file() && p.setting.as_ref() != Some(&path) {
            return None;
        }
        let version = parse_version(&run(&path)?)?;
        Some(Program { path, version })
    })
}

pub fn find(p: &Places) -> Option<Program> {
    find_with(p, &|path| output(path, &["version"]).ok().map(|o| o.0))
}

/// The sentence when the program is needed and none was found.
pub const NOT_FOUND: &str =
    "adb was not found. Install Android SDK Platform-Tools, or set Settings › Devices › ADB program.";

fn command(path: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(path);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

/// Runs the program to its end: (stdout, stderr, success).
fn output(path: &Path, args: &[&str]) -> Result<(String, String, bool), String> {
    let o = command(path, args).output().map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.success()))
}

/// `adb start-server`, run only when nothing answers on the server's port.
/// A port other than adb's own is passed as `-P` (and as
/// `ANDROID_ADB_SERVER_PORT`) so the server starts where the app looks.
pub fn start_server(program: &Program, port: Option<u16>) -> Result<(), String> {
    run_server(program, port, "start-server", false)
}

fn run_server(program: &Program, port: Option<u16>, verb: &str, verbose: bool) -> Result<(), String> {
    let port_arg = port.map(|p| p.to_string());
    let mut args: Vec<&str> = Vec::new();
    if let Some(p) = &port_arg {
        args.extend(["-P", p]);
    }
    args.push(verb);
    let mut c = command(&program.path, &args);
    if let Some(p) = &port_arg {
        c.env("ANDROID_ADB_SERVER_PORT", p);
    }
    if verbose {
        c.env("ADB_TRACE", "all");
    }
    let o = c.output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
    }
}

/// "Restart adb server…" after the user agreed (design decision 8): `adb
/// kill-server`, then `adb start-server`, with `ADB_TRACE=all` for the
/// verbose one. The only place a server is killed: the app never calls this
/// by itself (the test `only_the_users_press_restarts_a_server` keeps it so).
pub fn restart_server(program: &Program, port: Option<u16>, verbose: bool) -> Result<(), String> {
    run_server(program, port, "kill-server", false)?;
    run_server(program, port, "start-server", verbose)
}

/// The shell that finds `adb` on an SSH Device (design decision 4): the
/// Variable `adb` when set, else the first of PATH and the Android SDK's
/// usual folders that answers `version`. Prints the path on the first line,
/// then `adb version`'s output; prints nothing when none answers.
pub fn remote_find_command(variable: Option<&str>) -> String {
    let quote = crate::remote_command::shell_quote;
    let list = match variable.map(str::trim).filter(|v| !v.is_empty()) {
        Some(v) => quote(v),
        None => [
            "adb".to_string(),
            "\"${ANDROID_HOME:+$ANDROID_HOME/platform-tools/adb}\"".to_string(),
            "\"${ANDROID_SDK_ROOT:+$ANDROID_SDK_ROOT/platform-tools/adb}\"".to_string(),
            "\"$HOME/Android/Sdk/platform-tools/adb\"".to_string(),
            "\"$HOME/Library/Android/sdk/platform-tools/adb\"".to_string(),
        ]
        .join(" "),
    };
    let script = format!(
        "for c in {list}; do [ -n \"$c\" ] && out=$(\"$c\" version 2>/dev/null) && {{ echo \"$c\"; echo \"$out\"; exit 0; }}; done; exit 0"
    );
    format!("sh -c {}", quote(&script))
}

/// What `remote_find_command` printed: the path and the version, `None` when
/// no `adb` answered.
pub fn parse_remote_found(stdout: &str) -> Option<(String, ProgramVersion)> {
    let (path, rest) = stdout.split_once('\n')?;
    let version = parse_version(rest)?;
    Some((path.trim().to_string(), version))
}

/// `adb start-server` on an SSH Device, with `-P` when its adb server is on
/// another port.
pub fn remote_start_command(adb_path: &str, port: u16) -> String {
    let adb = crate::remote_command::shell_quote(adb_path);
    if port == 5037 { format!("{adb} start-server") } else { format!("{adb} -P {port} start-server") }
}

/// The step "Started adb 1.0.41 on lab-box (~/Android/Sdk/platform-tools/adb)".
pub fn remote_started_words(version: &ProgramVersion, ssh_device: &str, path: &str) -> String {
    format!("Started adb {} on {ssh_device} ({path})", version.text)
}

/// When no `adb` was found on an SSH Device.
pub fn remote_not_found_words(ssh_device: &str) -> String {
    format!(
        "adb was not found on {ssh_device}. Install Android SDK Platform-Tools there, with `adb` on its PATH or in ~/Android/Sdk/platform-tools."
    )
}

/// Why pairing may not go ahead as is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairCheck {
    Ok,
    /// Older than platform-tools 30: it cannot pair.
    TooOld(String),
    /// Another version than the running server: pairing restarts the server.
    AskFirst { program: u32, server: u32 },
}

pub fn pair_check(program: &Program, server_protocol: Option<u32>) -> PairCheck {
    if program.version.tools_major.is_some_and(|m| m < 30) {
        return PairCheck::TooOld(format!(
            "adb {} cannot pair: Wireless debugging needs Platform-Tools 30 or newer.",
            program.version.text
        ));
    }
    match server_protocol {
        Some(s) if s != program.version.protocol => PairCheck::AskFirst { program: program.version.protocol, server: s },
        _ => PairCheck::Ok,
    }
}

/// The question asked before pairing with another version.
pub fn pair_question(program: u32, server: u32) -> String {
    format!(
        "Your adb ({program}) is not the running adb server ({server}): pairing restarts the server and drops Android Studio's devices. Pair anyway?"
    )
}

/// `adb pair <addr> <code>`: `Ok` with "Paired with <host>", else adb's words.
/// The code is passed as an argument only; it is never written anywhere.
pub fn pair(program: &Program, addr: &str, code: &str) -> Result<String, String> {
    let (out, err, ok) = output(&program.path, &["pair", addr, code])?;
    let text = format!("{}{}", out.trim(), err.trim());
    if ok && text.contains("Successfully paired") {
        let host = addr.rsplit_once(':').map_or(addr, |(h, _)| h);
        Ok(format!("Paired with {host}"))
    } else {
        Err(if text.is_empty() { "Pairing failed".into() } else { text.replace(code, "••••••") })
    }
}

/// The address and port to `adb connect` to the device at `host`, from the output of
/// [`super::transport::mdns_services`]: the `_adb-tls-connect` service on that host. A host that
/// advertises it twice gives the last one. None: not advertised (yet).
pub fn connect_endpoint(services: &str, host: &str) -> Option<(String, u16)> {
    let host = host.trim().trim_matches(['[', ']']);
    services
        .lines()
        .filter_map(|line| {
            let mut cols = line.split_whitespace();
            let (_, kind, at) = (cols.next()?, cols.next()?, cols.next()?);
            if !kind.contains("_adb-tls-connect") {
                return None;
            }
            let (h, port) = at.rsplit_once(':')?;
            if h.trim_matches(['[', ']']) != host {
                return None;
            }
            let port = port.parse::<u16>().ok().filter(|p| *p != 0)?;
            Some((host.to_string(), port))
        })
        .last()
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUT: &str = "Android Debug Bridge version 1.0.41\nVersion 37.0.0-14910828\nInstalled as /x/adb\n";

    #[test]
    fn version_text() {
        let v = parse_version(OUT).unwrap();
        assert_eq!((v.text.as_str(), v.protocol, v.tools_major), ("1.0.41", 41, Some(37)));
        assert_eq!(parse_version("Android Debug Bridge version 1.0.39\n").unwrap().tools_major, None);
        assert!(parse_version("nope").is_none());
    }

    #[test]
    fn search_order_on_macos() {
        let p = Places {
            setting: Some("/custom/adb".into()),
            android_home: Some("/sdk1".into()),
            android_sdk_root: Some("/sdk2".into()),
            home: Some("/Users/me".into()),
            path_var: Some("/bin:/opt/homebrew/bin".into()),
            os: Os::MacOs,
            ..Places::default()
        };
        let c: Vec<String> = candidates(&p).iter().map(|p| p.display().to_string()).collect();
        assert_eq!(
            c,
            [
                "/custom/adb",
                "/sdk1/platform-tools/adb",
                "/sdk2/platform-tools/adb",
                "/Users/me/Library/Android/sdk/platform-tools/adb",
                "/opt/homebrew/bin/adb",
                "/usr/local/bin/adb",
                "/bin/adb",
            ]
        );
    }

    #[test]
    fn windows_and_linux_sdk_folders() {
        let w = Places { local_app_data: Some("/lad".into()), os: Os::Windows, ..Places::default() };
        assert_eq!(candidates(&w), vec![PathBuf::from("/lad/Android/Sdk/platform-tools/adb.exe")]);
        let l = Places { home: Some("/home/me".into()), os: Os::Linux, ..Places::default() };
        assert_eq!(candidates(&l), vec![PathBuf::from("/home/me/Android/Sdk/platform-tools/adb")]);
    }

    #[test]
    fn first_that_answers_wins() {
        let dir = std::env::temp_dir().join(format!("adb-find-{}", std::process::id()));
        let sdk = dir.join("sdk/platform-tools");
        std::fs::create_dir_all(&sdk).unwrap();
        std::fs::write(sdk.join("adb"), "").unwrap();
        std::fs::write(dir.join("adb"), "").unwrap();
        let p = Places {
            android_home: Some(dir.join("sdk")),
            path_var: Some(dir.clone().into_os_string()),
            os: Os::Linux,
            ..Places::default()
        };
        let broken_sdk = sdk.join("adb");
        let found = find_with(&p, &|path| (path != broken_sdk).then(|| OUT.to_string())).unwrap();
        assert_eq!(found.path, dir.join("adb"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn finding_adb_on_an_ssh_device() {
        let cmd = remote_find_command(None);
        assert!(cmd.starts_with("sh -c '") && cmd.contains("platform-tools/adb"), "{cmd}");
        assert!(remote_find_command(Some("/opt/adb")).contains("for c in '\\''/opt/adb'\\''; do"));
        let (path, v) = parse_remote_found("/home/me/Android/Sdk/platform-tools/adb\nAndroid Debug Bridge version 1.0.41\nVersion 37.0.0-1\n").unwrap();
        assert_eq!((path.as_str(), v.text.as_str()), ("/home/me/Android/Sdk/platform-tools/adb", "1.0.41"));
        assert!(parse_remote_found("").is_none());
        assert_eq!(remote_start_command("adb", 5037), "'adb' start-server");
        assert_eq!(remote_start_command("a b", 5038), "'a b' -P 5038 start-server");
        assert_eq!(
            remote_started_words(&v, "lab-box", "~/Android/Sdk/platform-tools/adb"),
            "Started adb 1.0.41 on lab-box (~/Android/Sdk/platform-tools/adb)"
        );
    }

    #[test]
    fn the_find_script_runs_in_a_shell() {
        // A real `sh`: an `adb` that answers is found; none found prints nothing.
        let dir = std::env::temp_dir().join(format!("adb-remote-find-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("adb");
        std::fs::write(&fake, "#!/bin/sh\necho 'Android Debug Bridge version 1.0.41'\necho 'Version 37.0.0-1'\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
            let run = |cmd: String| String::from_utf8(Command::new("sh").arg("-c").arg(cmd).env_remove("ANDROID_HOME").env("PATH", "/usr/bin:/bin").output().unwrap().stdout).unwrap();
            let found = parse_remote_found(&run(remote_find_command(Some(fake.to_str().unwrap())))).unwrap();
            assert_eq!(found.0, fake.to_str().unwrap());
            assert_eq!(run(remote_find_command(Some("/nowhere/adb"))), "");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_the_users_press_restarts_a_server() {
        // `restart_server` is the one way to kill a server; it may be called from
        // the Settings code that answers the user's agreement, and from the agent's
        // `adb.restart_server`, which needs the user's agreement as `confirm: true`.
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut callers = Vec::new();
        let mut stack = vec![src];
        while let Some(dir) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if !matches!(p.file_name().and_then(|n| n.to_str()), Some("target" | "vendor" | "tests" | "testdata")) {
                        stack.push(p);
                    }
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let text = std::fs::read_to_string(&p).unwrap_or_default();
                    if text.contains("restart_server(") && !text.contains("fn only_the_users_press_restarts_a_server") {
                        callers.push(p.file_name().unwrap().to_string_lossy().into_owned());
                    }
                }
            }
        }
        callers.sort();
        assert!(callers.iter().all(|f| f == "settings.rs" || f == "adb_server.rs" || f == "agent_adb.rs"), "restart_server called from {callers:?}");
    }

    #[test]
    fn pairing_checks() {
        let prog = |protocol, tools| Program {
            path: "/a".into(),
            version: ProgramVersion { text: format!("1.0.{protocol}"), protocol, tools_major: tools },
        };
        assert_eq!(pair_check(&prog(41, Some(37)), Some(41)), PairCheck::Ok);
        assert_eq!(pair_check(&prog(41, Some(37)), None), PairCheck::Ok);
        assert_eq!(pair_check(&prog(41, Some(37)), Some(40)), PairCheck::AskFirst { program: 41, server: 40 });
        assert!(matches!(pair_check(&prog(40, Some(29)), Some(40)), PairCheck::TooOld(_)));
        assert_eq!(
            pair_question(41, 40),
            "Your adb (41) is not the running adb server (40): pairing restarts the server and drops Android Studio's devices. Pair anyway?"
        );
    }

    #[test]
    fn connect_endpoint_of_a_paired_host() {
        let out = "List of discovered mdns services\nadb-R58N-abc\t_adb-tls-pairing._tcp\t192.168.1.23:37000\nadb-R58N-abc\t_adb-tls-connect._tcp\t192.168.1.23:41234\nadb-OTHER-def\t_adb-tls-connect._tcp\t192.168.1.40:39999\n";
        assert_eq!(connect_endpoint(out, "192.168.1.23"), Some(("192.168.1.23".to_string(), 41234)));
        assert_eq!(connect_endpoint(out, " 192.168.1.40 "), Some(("192.168.1.40".to_string(), 39999)));
        assert_eq!(connect_endpoint(out, "192.168.1.99"), None);
        assert_eq!(connect_endpoint("adb-x\t_adb-tls-pairing._tcp\t10.0.0.2:37000\n", "10.0.0.2"), None, "the pairing port is not the connect port");
        assert_eq!(connect_endpoint("", "10.0.0.2"), None);
    }
}
