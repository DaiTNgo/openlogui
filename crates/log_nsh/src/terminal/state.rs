//! Where the Terminal can run (a Device with a Shell), how its prompt says it, and the kinds of line it prints.

use crate::kit::cut_middle;
use log_core::device::Device;

/// The id prefix of a Terminal Command in the palette's registry: `terminal./<name>`.
pub(crate) const PREFIX: &str = "terminal./";

// ----- where the Terminal is (what needs the window: `actions.rs`) ---------------------

/// What the Terminal says where it cannot run anything.
pub const NO_DEVICE: &str = "This Log Space has no Device to run commands on";

/// `name` when the Terminal can run on it: a Device of a Connection Type
/// that runs commands (SSH, ADB; [`Kind::runs_commands`]), not this Mac.
/// Serial, Telnet and Browser run none, so a Live Log Space that follows one
/// has no Terminal. A name that is no saved Device (deleted since) keeps its Terminal.
///
/// [`Kind::runs_commands`]: log_core::device::Kind::runs_commands
pub fn shell_device(name: &str, devices: &[Device]) -> Option<String> {
    if name == crate::kit::os_words::LOCAL_DEVICE {
        return None;
    }
    devices.iter().find(|d| d.name == name).is_none_or(|d| d.kind.runs_commands()).then(|| name.to_string())
}

/// The Command Palette's commands that need the Terminal: its own
/// (`terminal.…`, each Terminal Command) and "Move Terminal to…".
#[cfg(test)]
pub fn needs_terminal(id: &str) -> bool {
    crate::command::needs_terminal(id)
}

/// A Terminal Command: one of the `commands.toml` entries `register` puts in
/// the Command Palette's registry, at runtime, as `terminal./<name>`. Each
/// runs a shell command on the Device (in the Terminal, or in its Commands
/// tab), so MCP's `run_command` never runs one. The Terminal's own commands
/// (`terminal.toggle`, "Move Terminal to…") run nothing on the Device and
/// are not Terminal Commands.
pub fn is_terminal_command(id: &str) -> bool {
    id.starts_with(PREFIX)
}

/// The Device's name as the prompt says it: cut in the middle past 24 characters.
pub fn prompt_name(name: &str) -> String {
    cut_middle(name, 24)
}

/// What is typed for a command running, as it is sent: a `!` the Terminal's
/// habit puts first is dropped (`!ls` to a shell the command opened is
/// `ls`); `!!` sends one `!`.
pub(crate) fn as_input(typed: &str) -> String {
    typed.strip_prefix('!').unwrap_or(typed).to_string()
}

/// A folder as the prompt says it: the home folder as `~`, cut in the
/// middle past 32 characters.
pub fn prompt_dir(dir: &str, home: &str) -> String {
    let short = if !home.is_empty() && home != "/" && dir == home {
        "~".to_string()
    } else if !home.is_empty() && home != "/" && dir.starts_with(&format!("{home}/")) {
        format!("~{}", &dir[home.len()..])
    } else {
        dir.to_string()
    };
    cut_middle(&short, 32)
}

/// `line`, typed in the Terminal's own shell in `folder` (its folder and home),
/// as a step that does the same: a step starts in the home folder. A folder
/// under home is said as `~/…`, so the step fits another user too.
pub(crate) fn step_in(folder: Option<&(String, String)>, line: &str) -> String {
    let Some((dir, home)) = folder.filter(|(dir, home)| dir != home && !dir.is_empty()) else {
        return line.to_string();
    };
    // Outside the quotes: a quoted `~` is no home.
    let (tilde, rest) = match dir.strip_prefix(&format!("{home}/")).filter(|_| home.len() > 1) {
        Some(rest) => ("~/", rest),
        None => ("", dir.as_str()),
    };
    let plain = rest.chars().all(|c| c.is_ascii_alphanumeric() || "/._-+,:@%".contains(c));
    let rest = if plain { rest.to_string() } else { super::shell::quote(rest) };
    format!("cd {tilde}{rest} && {line}")
}

/// The kinds of line the Terminal's console and a Commands tab print.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// What was typed.
    You,
    Out,
    Err,
    /// The app's own words (`runs …`, `▸ Opened …`).
    Note,
    /// How many lines a command caused.
    Caused,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_drops_the_habits_bang() {
        assert_eq!(as_input("!ls -la"), "ls -la");
        assert_eq!(as_input("!!x"), "!x");
        assert_eq!(as_input("yes"), "yes");
        assert_eq!(as_input(""), "");
    }

    #[test]
    fn a_step_starts_where_its_line_was_typed() {
        let at = |dir: &str, home: &str| step_in(Some(&(dir.to_string(), home.to_string())), "./deploy.sh");
        assert_eq!(step_in(None, "./deploy.sh"), "./deploy.sh");
        assert_eq!(at("/home/u", "/home/u"), "./deploy.sh");
        assert_eq!(at("/home/u/app", "/home/u"), "cd ~/app && ./deploy.sh");
        assert_eq!(at("/home/user2", "/home/u"), "cd /home/user2 && ./deploy.sh");
        assert_eq!(at("/srv/api", "/home/u"), "cd /srv/api && ./deploy.sh");
        // Android's home is `/`, or none is told.
        assert_eq!(at("/sdcard", "/"), "cd /sdcard && ./deploy.sh");
        assert_eq!(at("/sdcard", ""), "cd /sdcard && ./deploy.sh");
        assert_eq!(at("/home/u/my app", "/home/u"), "cd ~/'my app' && ./deploy.sh");
        assert_eq!(at("/srv/it's", "/home/u"), r"cd '/srv/it'\''s' && ./deploy.sh");
        // Whole, however long: the prompt's words are cut.
        let long = format!("/srv/{}", "a".repeat(60));
        assert_eq!(at(&long, "/home/u"), format!("cd {long} && ./deploy.sh"));
    }

    #[test]
    fn a_long_device_name_is_cut_in_the_middle() {
        assert_eq!(prompt_name("prod-2"), "prod-2");
        assert_eq!(prompt_name("a".repeat(24).as_str()), "a".repeat(24));
        let cut = prompt_name("payments-eu-west-1-primary-replica-07");
        assert_eq!(cut.chars().count(), 24);
        assert_eq!(cut, "payments-eu…y-replica-07");
        assert!(needs_terminal("terminal.toggle") && needs_terminal("terminal./smoke") && needs_terminal("bottom_view.terminal_split"));
        assert!(!needs_terminal("bottom_view.inspector_split") && !needs_terminal("inspector.toggle"));
        assert!(is_terminal_command("terminal./smoke") && is_terminal_command("terminal./tail-errors"));
        assert!(!is_terminal_command("terminal.toggle") && !is_terminal_command("bottom_view.terminal_split") && !is_terminal_command("commands.new"));
    }

    /// The Terminal is only on a Live Log Space that follows a Device with a Shell.
    #[test]
    fn only_a_device_with_a_shell_has_a_terminal() {
        use log_core::device::Kind;
        let devices: Vec<Device> = [("prod-2", Kind::Ssh), ("tv-box", Kind::Adb), ("board-01", Kind::Serial), ("router-old", Kind::Telnet), ("chrome-dev", Kind::Browser)].iter().map(|(n, k)| Device::new(n, *k)).collect();
        assert_eq!(shell_device("prod-2", &devices).as_deref(), Some("prod-2"));
        assert_eq!(shell_device("tv-box", &devices).as_deref(), Some("tv-box"));
        for n in ["board-01", "router-old", "chrome-dev"] {
            assert_eq!(shell_device(n, &devices), None, "{n}");
        }
        // This Mac has none either.
        assert_eq!(shell_device(crate::kit::os_words::LOCAL_DEVICE, &devices), None);
    }
}
