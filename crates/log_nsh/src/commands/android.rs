//! The Android Command Set (openspec adb-logcat, decision 12): four
//! commands written into the user's own commands, limited to ADB, when the
//! first ADB Device is saved. They are the user's from then on (edit,
//! rename, delete); a mark in the config folder keeps them from being
//! written again, even after they are deleted.

use super::model::TermCmd;
use super::store::{self, CmdText};
use log_core::device::{APP_VAR, Device, Kind};
use std::path::Path;

/// The file whose presence says the commands were written once.
pub const MADE_MARK: &str = "android-commands-made";

/// What the Set holds.
pub fn commands() -> Vec<CmdText> {
    let adb = |name: &str, about: &str, run: &str, ask: bool| CmdText {
        name: name.into(),
        about: about.into(),
        run: vec![run.into()],
        types: vec![Kind::Adb],
        ask,
        ..CmdText::default()
    };
    vec![
        adb("app-restart", "Stop the app and start it again", "am force-stop {package} && monkey -p {package} -c android.intent.category.LAUNCHER 1", false),
        adb("app-stop", "Stop the app", "am force-stop {package}", false),
        adb("logcat-clear", "Empty the device's log buffers (for every reader)", "logcat -c", true),
        adb("logcat-stats", "Show the size and use of the device's log buffers", "logcat -S", false),
    ]
}

/// Writes the commands into `user` unless `mark` is there; a command of
/// the same name already there is left as it is. True: they were written.
pub fn write_once(user: &Path, mark: &Path) -> Result<bool, String> {
    if mark.exists() {
        return Ok(false);
    }
    let have = std::fs::read_to_string(user).unwrap_or_default();
    for c in commands() {
        let taken = have.lines().any(|l| {
            let l = l.trim();
            l.starts_with("name") && l.split_once('=').is_some_and(|(_, v)| v.trim().trim_matches('"').trim_start_matches('/') == c.name)
        });
        if !taken {
            store::put(user, None, &c)?;
        }
    }
    if let Some(d) = mark.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    std::fs::write(mark, b"").map_err(|e| format!("{}: {e}", mark.display()))?;
    Ok(true)
}

/// An ADB Device was saved: the Android commands, once.
pub fn device_saved(kind: Kind) {
    if kind != Kind::Adb {
        return;
    }
    let mark = crate::files::paths::config_dir().join(MADE_MARK);
    if let Err(e) = write_once(&super::model::user_file(), &mark) {
        log::warn!("write the Android commands failed: {e}");
    }
}

/// Whether `c` needs an app without naming `package` among what it takes: a
/// step of it (or of a command it runs with no words) has `{package}`.
fn takes_app(cmds: &[TermCmd], c: &TermCmd, depth: usize) -> bool {
    if super::engine::arg_names(&c.args).iter().any(|n| n == APP_VAR) {
        return false;
    }
    c.run.iter().map(|s| s.trim()).any(|step| {
        if step.contains("{package}") {
            return true;
        }
        let Some(name) = step.strip_prefix('/').filter(|n| !n.contains(char::is_whitespace)) else { return false };
        depth < super::engine::DEPTH && cmds.iter().find(|c| c.name == name).is_some_and(|c| takes_app(cmds, c, depth + 1))
    })
}

/// What `c` takes, and the Device it is filled from, on `dev`. An ADB Device
/// with no stored app takes the app of its open Logcats (`open`): with one,
/// the Device is given it and nothing is asked; with none or several,
/// `<package>` is added to what the command takes (before its `[optional]`
/// values), so it is asked as any value is. Else both are as they are.
pub(crate) fn with_app(cmds: &[TermCmd], c: &TermCmd, dev: Option<&Device>, open: &[String]) -> (String, Option<Device>) {
    let Some(d) = dev.filter(|d| d.kind == Kind::Adb && d.first_app().is_none() && takes_app(cmds, c, 0)) else {
        return (c.args.clone(), dev.cloned());
    };
    let mut own = d.clone();
    // An empty `package` variable is no stored app either.
    own.set_app("");
    if let [app] = open {
        own.set_app(app);
        return (c.args.clone(), Some(own));
    }
    let mut words: Vec<&str> = c.args.split_whitespace().collect();
    let at = words.iter().position(|w| w.starts_with('[')).unwrap_or(words.len());
    words.insert(at, "<package>");
    (words.join(" "), Some(own))
}

/// Why a step that still has `{package}` cannot run on `device`.
pub fn no_package(device: &str) -> String {
    format!("{device} has no package: no default app is stored for it")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(name: &str, args: &str, run: &str) -> TermCmd {
        TermCmd { name: name.into(), args: args.into(), about: String::new(), run: vec![run.into()], key: String::new(), types: Vec::new(), ask: false, from: super::super::model::Source::Built }
    }

    #[test]
    fn a_device_with_no_app_takes_the_open_logcats() {
        let stop = cmd("app-stop", "", "am force-stop {package}");
        let all = [stop.clone(), cmd("again", "", "/app-stop")];
        let bare = Device::new("pixel-7", Kind::Adb);
        let open = |apps: &[&str]| apps.iter().map(|a| a.to_string()).collect::<Vec<_>>();
        let app_of = |d: Option<Device>| d.and_then(|d| d.first_app());
        // One app: it is used, nothing asked; through a nested command too.
        for c in &all {
            let (args, d) = with_app(&all, c, Some(&bare), &open(&["com.a"]));
            assert_eq!((args.as_str(), app_of(d).as_deref()), ("", Some("com.a")), "{}", c.name);
        }
        // None or several: `<package>` is asked.
        for apps in [open(&[]), open(&["com.a", "com.b"])] {
            let (args, d) = with_app(&all, &all[1], Some(&bare), &apps);
            assert_eq!((args.as_str(), app_of(d)), ("<package>", None), "{apps:?}");
        }
        assert_eq!(with_app(&all, &cmd("x", "<a> [n]", "x {package}"), Some(&bare), &[]).0, "<a> <package> [n]");
        // A stored app stays, whatever is open.
        let mut old = bare.clone();
        old.set_app("com.old");
        let (args, d) = with_app(&all, &stop, Some(&old), &open(&["com.a"]));
        assert_eq!((args.as_str(), app_of(d).as_deref()), ("", Some("com.old")));
        // Not ADB, no `{package}`, or a command that names it: as it is.
        let ssh = Device::new("prod", Kind::Ssh);
        assert_eq!(with_app(&all, &stop, Some(&ssh), &open(&["com.a"])), (String::new(), Some(ssh.clone())));
        for c in [cmd("clear", "", "logcat -c"), cmd("mine", "<package>", "am force-stop {package}")] {
            assert_eq!(with_app(&all, &c, Some(&bare), &open(&["com.a"])), (c.args.clone(), Some(bare.clone())), "{}", c.name);
        }
    }

    #[test]
    fn written_once_and_never_again() {
        let d = std::env::temp_dir().join(format!("log_nsh_android_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (user, mark) = (d.join("commands.toml"), d.join(MADE_MARK));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(&user, "# mine\n[[command]]\nname = \"app-stop\"\nrun = \"echo mine\"\n").unwrap();
        assert!(write_once(&user, &mark).unwrap());
        let text = std::fs::read_to_string(&user).unwrap();
        assert!(text.starts_with("# mine"), "{text}");
        assert!(text.contains("echo mine") && !text.contains("am force-stop {package}\""), "the user's /app-stop stays: {text}");
        assert!(text.contains("app-restart") && text.contains("logcat-clear") && text.contains("logcat-stats") && text.contains("logcat -S") && text.contains("types = [\"adb\"]"), "{text}");
        // Deleted since: not written again.
        std::fs::write(&user, "").unwrap();
        assert!(!write_once(&user, &mark).unwrap());
        assert_eq!(std::fs::read_to_string(&user).unwrap(), "");
        let _ = std::fs::remove_dir_all(&d);
    }
}
