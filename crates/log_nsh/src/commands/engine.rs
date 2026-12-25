//! How a Terminal Command runs: its steps expanded (`/name args` into
//! shell commands, `{1}` `{args}` `{device}` filled), then run in order on
//! the Device (`device::Remote::exec`), what they print said into a [`Sink`]:
//! the Terminal's console, or a Commands tab. A shell step no longer wanted
//! ([`Sink::live`] false: Stop, its tab closed, an MCP call's `timeout_s`
//! up) is ended on the Device, not only hidden: no thread or remote
//! process is left behind.

use crate::commands::model::{BUILT, CmdSet, Piece, TermCmd, has_value, pieces};
use log_core::device::Device;
use crate::ws::Ws;
use crate::terminal::exec::{Sink, shell};
use crate::terminal::Kind;
use std::rc::Rc;

/// The most nested `/command` steps followed.
pub(super) const DEPTH: usize = 4;

/// A step of a command: a built-in, or a shell command on the Device.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Step {
    Built(String, String),
    Shell(String),
    /// A `!` line typed in the Terminal: run in its own shell on the Device
    /// (`term_shell`) where the [`Sink`] has one, else as [`Step::Shell`].
    Typed(String),
    Note(String),
}

/// The names of what a command takes: `<service> [note]` -> `service`, `note`.
pub fn arg_names(spec: &str) -> Vec<String> {
    spec.split_whitespace().map(|w| w.trim_matches(|c| c == '<' || c == '>' || c == '[' || c == ']').to_string()).filter(|w| !w.is_empty()).collect()
}

/// `step` with its values put in: what `value` gives for each name (`None`: it stays as written). `\{name}`
/// becomes `{name}`, unless the step is `kept` to be filled later. What is put in is not looked at again.
fn put_in(step: &str, kept: bool, value: &dyn Fn(&str) -> Option<String>) -> String {
    pieces(step)
        .into_iter()
        .map(|p| match p {
            Piece::Text(t) => t.to_string(),
            Piece::Value(n) => value(n).unwrap_or_else(|| format!("{{{n}}}")),
            Piece::Literal(n) => format!("{}{{{n}}}", if kept { "\\" } else { "" }),
        })
        .collect()
}

/// The word typed for the value `name`: `args` all of them, `1` … `9` one each, and `service` the one for
/// `<service>` (nothing, when it was not typed). `None`: nothing of that name is typed.
fn typed_value(name: &str, spec: &str, args: &str) -> Option<String> {
    if name == "args" {
        return Some(args.to_string());
    }
    let at = arg_names(spec).iter().position(|n| n == name).or_else(|| (1..=9).position(|i: u8| i.to_string() == name))?;
    Some(args.split_whitespace().nth(at).unwrap_or("").to_string())
}

/// What `d` itself has for the value `name`: `device`, `user`, or its Device Variable.
fn device_value(name: &str, d: &Device) -> Option<String> {
    match name {
        "device" => Some(d.name.clone()),
        "user" => Some(d.user.clone()),
        _ => {
            let (_, v) = d.variables.iter().find(|(n, _)| n == name)?;
            // `{package}` is one app: the first of the several a Device may hold; with none it stays, and the
            // step says it has no package.
            if name == log_core::device::APP_VAR { d.first_app() } else { Some(v.clone()) }
        }
    }
}

/// The values of a step put in: the Device's own, then the words typed after the command's name. A Device
/// Variable may name other values.
fn fill(step: &str, dev: Option<&Device>, spec: &str, args: &str) -> String {
    let typed = |n: &str| typed_value(n, spec, args);
    let own = |n: &str| dev.and_then(|d| device_value(n, d));
    put_in(step, false, &|n| match own(n) {
        Some(v) => Some(put_in(&v, true, &|m| own(m).or_else(|| typed(m)))),
        None => typed(n),
    })
}

/// Whether a command takes a value it cannot run without: a `<name>` in its
/// `args` (`[name]` is one it may be given).
pub fn needs_value(spec: &str) -> bool {
    spec.split_whitespace().any(|w| w.starts_with('<'))
}

/// Why `/name args` cannot run: the first `<value>` of `spec` that `args`
/// gives no word for (the words go to the values in order, as [`fill`] puts
/// them). `None`: every value it needs is there.
pub fn missing_value(name: &str, spec: &str, args: &str) -> Option<String> {
    let given = args.split_whitespace().count();
    let named = spec.split_whitespace().filter(|w| !w.trim_matches(|c| c == '<' || c == '>' || c == '[' || c == ']').is_empty());
    let (_, need) = named.enumerate().find(|(i, w)| w.starts_with('<') && *i >= given)?;
    Some(format!("/{name} needs {need}: /{name} {} · nothing ran", spec.trim()))
}

/// Why `/name args` cannot run on `dev`: more words typed than the values
/// left there (`full` is the command's whole spec, [`spec_on`] takes out what
/// `dev` fills), so a word would land in no value, or in one the user did not
/// mean. A command whose steps take `{args}` (every word), or `{1}` … `{9}`
/// as far as the words go, takes them. The message names what the Device
/// fills and what to type: "prod-2 fills <service>: type /tail <lines>".
/// `None`: every word has a value to go to.
pub fn extra_words(name: &str, full: &str, dev: Option<&Device>, args: &str, run: &[String]) -> Option<String> {
    let spec = spec_on(full, dev);
    let given = args.split_whitespace().count();
    let room = arg_names(&spec).len().max((1..=9).rev().find(|i| run.iter().any(|s| has_value(s, &i.to_string()))).unwrap_or(0));
    if given <= room || run.iter().any(|s| has_value(s, "args")) {
        return None;
    }
    let typed = if spec.trim().is_empty() { format!("/{name}") } else { format!("/{name} {}", spec.trim()) };
    let filled: Vec<&str> = full.split_whitespace().filter(|w| arg_names(w).first().is_some_and(|n| dev.is_some_and(|d| d.fills(n)))).collect();
    Some(match dev.filter(|_| !filled.is_empty()) {
        Some(d) => format!("{} fills {}: type {typed} · nothing ran", d.name, filled.join(" ")),
        None if spec.trim().is_empty() => format!("/{name} takes no value: type {typed} · nothing ran"),
        None => format!("/{name} takes only {}: type {typed} · nothing ran", spec.trim()),
    })
}

/// The values of `spec` some of `devs` fill themselves ([`Device::fills`]:
/// a Device Variable of that name), each as `spec` writes it (`<service>`)
/// with the names of the Devices that fill it; a value none fills is left out.
/// Where no Device is known yet (the Commands dock, the form) this says which
/// values are not asked on which Devices.
pub fn filled_by(spec: &str, devs: &[Device]) -> Vec<(String, Vec<String>)> {
    spec.split_whitespace()
        .filter_map(|w| {
            let n = arg_names(w).into_iter().next()?;
            let by: Vec<String> = devs.iter().filter(|d| d.fills(&n)).map(|d| d.name.clone()).collect();
            (!by.is_empty()).then(|| (w.to_string(), by))
        })
        .collect()
}

/// Why `c`, of Command Set `set`, does not run on `dev`: its Set runs only on
/// other Devices, or it only on other Connection Types. `None`: it runs there.
/// The one rule wherever it is run or listed (the Terminal's `/` list, its
/// pins and `/help` show such a command greyed, with this as the reason).
pub(crate) fn not_on(set: Option<&CmdSet>, c: &TermCmd, dev: Option<&Device>) -> Option<String> {
    if let Some(set) = set.filter(|s| !s.runs_on(dev)) {
        return Some(format!("{} runs only on {}: not on {}", set.label(), set.scope(), dev.map_or("this Device".to_string(), |d| d.name.clone())));
    }
    // A command runs only on the Connection Types it names (commands-review 03).
    let d = dev.filter(|d| !c.runs_on_kind(d.kind))?;
    Some(c.nowhere_error().unwrap_or_else(|| format!("/{} runs only on {} Devices: {} is {}", c.name, c.types_text(), d.name, d.kind.label())))
}

/// Words that go before the command a shell runs (`if`, `!`, `sudo -n` …):
/// the command is the word after them.
const LEAD: [&str; 16] = ["!", "{", "if", "then", "do", "else", "elif", "while", "until", "time", "exec", "command", "env", "sudo", "nohup", "nice"];

/// The first value in `word` that what is typed after the command's name goes to: `{service}`, `{1}`, `{args}`.
fn typed_in(word: &str, spec: &str) -> Option<String> {
    pieces(word).into_iter().find_map(|p| match p {
        Piece::Value(n) => typed_value(n, spec, "").map(|_| format!("{{{n}}}")),
        _ => None,
    })
}

/// Whether a step as written lets the words typed after a command's name
/// pick what the shell runs: one of `{args}`, `{1}` … `{9}` or a value of
/// `spec` stands where the command is (at the step's start, or after `;`
/// `&&` `||` `|` `(` or a backquote, past `NAME=value`s and `sudo`-like
/// words), or where a variable's name is (`{1}=x`), or `{args}` (many
/// words) stands in one of the `NAME=value`s or words before the command.
/// A `/` step is looked at in the same way: its command's name is its first word.
pub(crate) fn value_at_head(step: &str, spec: &str) -> bool {
    let filled = |word: &str| typed_in(word, spec).is_some();
    let step = step.trim_start();
    let step = step.strip_prefix('!').or_else(|| step.strip_prefix('/')).unwrap_or(step);
    step.split(|c: char| ";&|()`\n".contains(c)).any(|part| {
        let mut lead = false;
        for word in part.split_whitespace() {
            let assigns = word.split_once('=').is_some_and(|(n, _)| !n.is_empty() && !n.starts_with(|c: char| c.is_ascii_digit()) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
            if assigns || LEAD.contains(&word) || (lead && word.starts_with('-')) {
                if has_value(word, "args") {
                    return true;
                }
                lead |= LEAD.contains(&word);
                continue;
            }
            return filled(word);
        }
        false
    })
}

/// Shell words a command stands after (`if`, `!`, `time` …): the command is
/// the word after them.
const KEYWORDS: [&str; 11] = ["!", "{", "if", "then", "do", "else", "elif", "while", "until", "time", "command"];

/// Whether `word` sets a variable before the command (`NAME=value`).
fn assigns(word: &str) -> bool {
    word.split_once('=').is_some_and(|(n, _)| !n.is_empty() && !n.starts_with(|c: char| c.is_ascii_digit()) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}

/// The words of a step as a shell roughly splits them, in parts: a part
/// ends at `;` `&` `|` `(` `)` a backquote or a line's end, a word at a
/// space; quoted text (`'…'`, `"…"`) stays in its word, quotes and all.
fn shell_parts(step: &str) -> Vec<Vec<String>> {
    let mut parts: Vec<Vec<String>> = Vec::new();
    let mut part: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut quote: Option<char> = None;
    for c in step.chars() {
        if let Some(q) = quote {
            word.push(c);
            if c == q {
                quote = None;
            }
        } else if c == '\'' || c == '"' {
            quote = Some(c);
            word.push(c);
        } else if ";&|()`\n".contains(c) || c.is_whitespace() {
            if !word.is_empty() {
                part.push(std::mem::take(&mut word));
            }
            if (!c.is_whitespace() || c == '\n') && !part.is_empty() {
                parts.push(std::mem::take(&mut part));
            }
        } else {
            word.push(c);
        }
    }
    if !word.is_empty() {
        part.push(word);
    }
    if !part.is_empty() {
        parts.push(part);
    }
    parts
}

/// Whether option `opt` of `runner` takes the next word as its value
/// (`sudo -u root`, `ssh -p 2222`), so that word is not the command.
fn takes_value(runner: &str, opt: &str) -> bool {
    let with: &[&str] = match runner {
        "sudo" => &["-u", "-g", "-C", "-D", "-h", "-p", "-r", "-t", "-T", "-U"],
        "xargs" => &["-a", "-d", "-E", "-I", "-L", "-n", "-P", "-s"],
        "env" => &["-u", "-C", "-S"],
        "exec" => &["-a"],
        "watch" => &["-n"],
        "ssh" => &["-B", "-b", "-c", "-D", "-E", "-e", "-F", "-I", "-i", "-J", "-L", "-l", "-m", "-O", "-o", "-p", "-Q", "-R", "-S", "-W", "-w"],
        "sh" | "bash" | "zsh" | "dash" | "ksh" => &["-o"],
        _ => &[],
    };
    with.contains(&opt)
}

/// Past the options of `runner` from word `j` (and the value of those that
/// take one, and `--`): where its next word is.
fn past_options(words: &[String], mut j: usize, runner: &str) -> usize {
    while let Some(w) = words.get(j) {
        if w == "--" {
            return j + 1;
        }
        if !w.starts_with('-') || w.len() < 2 {
            break;
        }
        j += if takes_value(runner, w) { 2 } else { 1 };
    }
    j
}

/// In one part of a step (its words): the value (`hole_in` names it) a
/// shell runs as a command, and what it goes after (`sh -c`, `sudo`,
/// `ssh prod-2` …). Only there: a value as an argument, or passed to
/// `sh -c '…'` as `$1`, is not one.
fn runs_value(words: &[String], hole_in: &dyn Fn(&str) -> Option<String>) -> Option<(String, String)> {
    let mut i = 0;
    loop {
        while words.get(i).is_some_and(|w| assigns(w) || KEYWORDS.contains(&w.as_str())) {
            i += 1;
        }
        let cmd = words.get(i)?.as_str();
        let base = cmd.rsplit('/').next().unwrap_or(cmd);
        match base {
            // `sh -c '…'`: the word after the options is shell code.
            "sh" | "bash" | "zsh" | "dash" | "ksh" => {
                let j = past_options(words, i + 1, base);
                let c = words[i + 1..j.min(words.len())].iter().any(|w| w.starts_with('-') && !w.starts_with("--") && w[1..].contains('c'));
                if !c {
                    return None;
                }
                let hole = hole_in(words.get(j)?.as_str())?;
                return Some((hole, format!("{base} -c")));
            }
            // Every word after `eval` is shell code.
            "eval" => {
                let hole = words[i + 1..].iter().find_map(|w| hole_in(w.as_str()))?;
                return Some((hole, "eval".to_string()));
            }
            // The word after these (past options and `NAME=value`s) is a command they run.
            "sudo" | "xargs" | "env" | "exec" | "nohup" | "watch" | "ssh" => {
                let mut j = past_options(words, i + 1, base);
                let mut runner = base.to_string();
                if base == "ssh" {
                    runner = format!("ssh {}", words.get(j)?);
                    j = past_options(words, j + 1, base);
                }
                while words.get(j).is_some_and(|w| assigns(w)) {
                    j += 1;
                }
                if let Some(hole) = hole_in(words.get(j)?.as_str()) {
                    return Some((hole, runner));
                }
                // The command it runs may run one too (`sudo sh -c '{1}'`).
                i = j;
            }
            _ => return None,
        }
    }
}

/// What the Terminal Command form says under a step that puts a value
/// (`{1}`, `{args}`, a `{name}` of `spec`) where a shell runs it as a
/// command: after `sh -c`, `bash -c`, `zsh -c`, `eval`, `sudo`, `xargs`,
/// `env`, `exec`, `nohup`, `watch`, or as the command of `ssh <host>`
/// ("{1} goes after `sh -c`: a value typed there runs as a command").
/// Only a warning to the author: nothing is refused (commands-review 17).
/// `None`: no value is there. A `/` step is another command's: its words
/// are that command's values.
pub fn shell_runs_value(step: &str, spec: &str) -> Option<String> {
    let hole_in = |word: &str| typed_in(word, spec);
    let step = step.trim_start();
    if step.starts_with('/') {
        return None;
    }
    let step = step.strip_prefix('!').unwrap_or(step);
    let (hole, runner) = shell_parts(step).iter().find_map(|words| runs_value(words, &hole_in))?;
    Some(format!("{hole} goes after `{runner}`: a value typed there runs as a command"))
}

/// `step` with only the Device's own values put in ([`device_value`]).
fn fill_device(step: &str, dev: Option<&Device>) -> String {
    let Some(d) = dev else { return step.to_string() };
    put_in(step, true, &|n| device_value(n, d))
}

/// What a command takes (`<service> <log_dir>`) when it runs on `dev`:
/// without the names that Device fills itself ([`Device::fills`]: its
/// Device Variables, `{device}`, `{user}`). The rule: a `{name}` of a
/// script is asked unless it is a Device Variable of the Device it runs
/// on; there the Device's value is used and nothing typed takes its place.
/// The words typed go, in order, to the names left.
pub fn spec_on(spec: &str, dev: Option<&Device>) -> String {
    let Some(d) = dev else { return spec.to_string() };
    spec.split_whitespace().filter(|w| arg_names(w).first().is_none_or(|n| !d.fills(n))).collect::<Vec<_>>().join(" ")
}

/// The apps of the open Logcats of the Device `name`.
fn open_apps(w: Ws, name: &str) -> Vec<String> {
    w.cmds.apps.with(|m| m.get(name).cloned()).unwrap_or_default()
}

/// How `c` runs on `dev` with `args` ([`super::android::call`]); `Err` says why not.
pub(crate) fn call_on(w: Ws, c: &TermCmd, dev: Option<&Device>, args: &str) -> Result<super::android::Call, String> {
    let (full, own) = app_on(w, c, dev);
    super::android::call(c, &full, own, args)
}

/// [`super::android::with_app`] over the commands loaded and the open
/// Logcats: what `c` takes on `dev`, and the Device that fills it.
pub(crate) fn app_on(w: Ws, c: &TermCmd, dev: Option<&Device>) -> (String, Option<Device>) {
    let open = dev.map(|d| open_apps(w, &d.name)).unwrap_or_default();
    w.cmds.loaded().with(|l| super::android::with_app(&l.cmds, c, dev, &open))
}

/// What `c` takes after its name when it runs on `dev` ([`spec_on`]), with
/// the `<package>` asked of an ADB Device that has no app to use.
pub(crate) fn spec_of(w: Ws, c: &TermCmd, dev: Option<&Device>) -> String {
    let (full, own) = app_on(w, c, dev);
    spec_on(&full, own.as_ref())
}

/// What `/name args` (or `!cmd`) runs on `dev`, step by step; `Err` says why not.
pub(crate) fn steps_on(w: Ws, line: &str, dev: Option<&Device>, depth: usize) -> Result<Vec<Step>, String> {
    expand(w, line, dev, depth, false)
}

/// [`steps_on`] for words an agent passes (over MCP): a command whose step
/// puts a word typed after its name where the shell takes the command it
/// runs (or a variable's name) is refused, so an agent's word can only be an
/// argument (ticket commands-review 08).
pub(crate) fn agent_steps_on(w: Ws, line: &str, dev: Option<&Device>) -> Result<Vec<Step>, String> {
    expand(w, line, dev, 0, true)
}

/// An agent's word cannot run there: why.
fn at_head(name: &str, step: &str) -> String {
    format!("/{name} cannot run for an agent: its step \"{}\" puts a value where the command it runs is, and an agent's word may only be an argument (the user can run it in the Terminal)", step.trim())
}

fn expand(w: Ws, line: &str, dev: Option<&Device>, depth: usize, agent: bool) -> Result<Vec<Step>, String> {
    if let Some(cmd) = line.strip_prefix('!') {
        let cmd = cmd.trim();
        return if cmd.is_empty() { Err("Type a shell command after !".into()) } else { Ok(vec![Step::Typed(cmd.to_string())]) };
    }
    let Some(rest) = line.strip_prefix('/') else {
        return Err("Type / for a command, or ! to run a shell command".into());
    };
    let (name, args) = rest.split_once(' ').map_or((rest, ""), |(n, a)| (n, a.trim()));
    if name == "launch" {
        if args.is_empty() {
            return Err("Which screen? /launch <screen>".into());
        }
        let Some(tpl) = w.cmds.loaded().with(|l| l.launch.clone()) else {
            return Err("No launch command: add launch = \"…{screen}…\" to .logviewer/commands.toml".into());
        };
        if agent && value_at_head(&tpl, "<screen>") {
            return Err(at_head("launch", &tpl));
        }
        // A Device with no stored app takes the one app of its open Logcats.
        let mut own = dev.cloned();
        if let Some(d) = own.as_mut() {
            super::android::give_open_app(d, &open_apps(w, &d.name));
        }
        let cmd = fill_device(&tpl.replace("{screen}", args), own.as_ref());
        if let Some(d) = dev.filter(|_| has_value(&cmd, "package")) {
            return Err(super::android::no_package(&d.name));
        }
        return Ok(vec![Step::Shell(cmd), Step::Note(format!("▸ Opened {args} on the test device"))]);
    }
    if BUILT.iter().any(|b| b.0 == name) {
        return Ok(vec![Step::Built(name.to_string(), args.to_string())]);
    }
    let Some(c) = w.cmds.loaded().with(|l| l.cmds.iter().find(|c| c.name == name).cloned()) else {
        return Err(format!("No command /{name} · /help lists them"));
    };
    if depth >= DEPTH {
        return Err(format!("/{name} runs commands too deep"));
    }
    // A Set chosen for some Devices runs only there; a command only on the
    // Connection Types it names.
    let set = w.cmds.loaded().with(|l| l.set_of(&c.from).cloned());
    if let Some(why) = not_on(set.as_ref(), &c, dev) {
        return Err(why);
    }
    // What the Device fills itself (its Device Variables) is not asked, and
    // a word typed does not take its place (commands-review 11).
    let call = call_on(w, &c, dev, args)?;
    let mut out = Vec::new();
    for step in &c.run {
        // What a step is, a nested `/command` or a shell command, is read
        // from it as written: a value put in cannot make it another.
        let raw = step.trim_start();
        if agent && value_at_head(raw, &call.asked) {
            return Err(at_head(name, step));
        }
        // The Device's own values go in first; what is typed fills what is left.
        let s = fill(raw, call.on.as_ref(), &call.spec, &call.args);
        // The Android commands take the app from the Device (stored, of its open Logcat, or typed).
        if let Some(d) = dev.filter(|_| has_value(&fill_device(raw, call.on.as_ref()), "package") && typed_value("package", &call.spec, "").is_none()) {
            return Err(super::android::no_package(&d.name));
        }
        if raw.starts_with('/') {
            // With words of its own and no app to need, it is asked about the Device as saved.
            let mut words = raw.trim_start_matches('/').split_whitespace();
            let first = words.next().unwrap_or("");
            let needs_app = w.cmds.loaded().with(|l| l.cmds.iter().find(|c| c.name == first).is_some_and(|c| super::android::takes_app(&l.cmds, c, 0)));
            let on = if words.next().is_none() || needs_app { call.on.as_ref() } else { dev };
            out.extend(expand(w, &s, on, depth + 1, agent)?);
        } else {
            let cmd = (if raw.starts_with('!') { s.strip_prefix('!').unwrap_or(&s) } else { s.as_str() }).trim().to_string();
            out.push(Step::Note(format!("runs {cmd}")));
            out.push(Step::Shell(cmd));
        }
    }
    Ok(out)
}

/// Runs `steps` in order on `dev`, saying each into `sink`; a step that
/// fails stops the rest. Whether all ended well, and the Device a shell
/// step ran on.
pub(crate) async fn run_steps(steps: Vec<Step>, dev: Option<Device>, sink: Rc<dyn Sink>) -> (bool, Option<String>) {
    let mut on: Option<String> = None;
    for step in steps {
        if !sink.live() {
            return (false, on);
        }
        match step {
            Step::Note(n) => sink.say(Kind::Note, n),
            Step::Built(name, args) => sink.built(&name, &args),
            Step::Shell(cmd) | Step::Typed(cmd) if dev.is_none() => {
                let _ = cmd;
                sink.say(Kind::Err, "No Device to run on: follow files on a Device first".into());
                return (false, on);
            }
            Step::Shell(cmd) => {
                let d = dev.clone().expect("a Device");
                on = Some(d.name.clone());
                if !shell(sink.clone(), d, cmd).await {
                    return (false, on);
                }
            }
            Step::Typed(cmd) => {
                let d = dev.clone().expect("a Device");
                on = Some(d.name.clone());
                let ok = match sink.shell_space() {
                    Some(space) => crate::terminal::shell::run(sink.clone(), space, d, cmd).await,
                    None => shell(sink.clone(), d, cmd).await,
                };
                if !ok {
                    return (false, on);
                }
            }
        }
    }
    (true, on)
}

#[cfg(test)]
mod tests {
    use super::*;
    use log_core::device;

    #[test]
    fn fills_args() {
        assert_eq!(fill("curl -d order={1} {2}", None, "", "8816 eu"), "curl -d order=8816 eu");
        assert_eq!(fill("say {args}", None, "", "a b"), "say a b");
        assert_eq!(fill("systemctl restart {service} {n}", None, "<service> [n]", "api 5"), "systemctl restart api 5");
    }

    #[test]
    fn a_needed_value_left_out_is_named() {
        assert!(needs_value("<service>"));
        assert!(needs_value("[note] <order>"));
        assert!(!needs_value("[n]"));
        assert!(!needs_value(""));
        assert_eq!(missing_value("logs", "<service>", ""), Some("/logs needs <service>: /logs <service> · nothing ran".to_string()));
        assert_eq!(missing_value("logs", "<service>", "api"), None);
        assert_eq!(missing_value("tail", "<service> [n]", "api"), None);
        assert_eq!(missing_value("tail", "[n]", ""), None);
        assert_eq!(missing_value("", "", ""), None);
        // The words go to the values in order: one word is `[note]`'s.
        assert!(missing_value("ship", "[note] <order>", "rush").is_some_and(|m| m.starts_with("/ship needs <order>")));
        assert_eq!(missing_value("ship", "[note] <order>", "rush 8816"), None);
    }

    #[test]
    fn a_value_where_the_command_is_is_found() {
        // Where the command is: at the start, after a separator, past NAME=value and sudo.
        for head in ["{1}", "{args}", "{cmd} --status", "!{1} x", "/{1}", "cd /x && {1}", "ls | {2}", "a; {args}", "FOO=1 {1}", "sudo {1}", "sudo -n {service}", "$({1})", "if {1}; then x; fi"] {
            assert!(value_at_head(head, "<cmd> <service>"), "{head}");
        }
        // Where a variable's name is, or many words before the command.
        for head in ["{1}=x ls", "LD_{1}=x ls", "FOO={args} ls", "{1}"] {
            assert!(value_at_head(head, ""), "{head}");
        }
        // Only arguments.
        for arg in ["systemctl restart {service}", "echo {args}", "/other {1}", "!grep {1} /var/log/x", "curl -d order={1} {2}", "FOO={1} ls", "ls {device}", "{device} {1}", "sudo systemctl restart {service}", "cd {1}", "x | grep {1}"] {
            assert!(!value_at_head(arg, "<service>"), "{arg}");
        }
        // `{name}` is a value only when the command takes it.
        assert!(!value_at_head("{other} x", "<service>"));
        assert!(value_at_head("{other} x", "<other>"));
    }

    #[test]
    fn a_value_a_shell_runs_as_a_command_is_warned() {
        let warn = |step: &str| shell_runs_value(step, "<service>");
        assert_eq!(warn("sh -c {1}").as_deref(), Some("{1} goes after `sh -c`: a value typed there runs as a command"));
        assert_eq!(warn("bash -lc 'systemctl restart {service}'").as_deref(), Some("{service} goes after `bash -c`: a value typed there runs as a command"));
        for (step, runner) in [
            ("zsh -c \"{args}\"", "zsh -c"),
            // A shell by its path is written with `!` (a step starting `/` is a nested command).
            ("!/bin/sh -c {1}", "sh -c"),
            ("bash -o pipefail -c '{1} | head'", "bash -c"),
            ("eval {1}", "eval"),
            ("eval echo {service}", "eval"),
            ("sudo {1}", "sudo"),
            ("sudo -u root {1}", "sudo"),
            ("ls | xargs {1}", "xargs"),
            ("env FOO=1 {1}", "env"),
            ("exec {service}", "exec"),
            ("nohup {1} &", "nohup"),
            ("watch -n 5 {1}", "watch"),
            ("ssh prod-2 {1}", "ssh prod-2"),
            ("ssh -p 2222 prod-2 {1} --now", "ssh prod-2"),
            ("sudo sh -c '{1}'", "sh -c"),
            ("cd /tmp && bash -c \"x; {1}\"", "bash -c"),
            ("!sh -c {1}", "sh -c"),
            ("if true; then sudo {1}; fi", "sudo"),
        ] {
            let w = warn(step).unwrap_or_else(|| panic!("no warning: {step}"));
            assert!(w.contains(&format!("after `{runner}`")), "{step}: {w}");
        }
        // A value as an argument, or passed to the shell as `$1`: nothing said.
        for step in [
            "systemctl restart {service}",
            "sudo systemctl restart {service}",
            "sh -c 'echo $1' _ {1}",
            "sh -c uptime {1}",
            "sh {1}",
            "sudo -u {1} ls",
            "ssh {1} uptime",
            "env FOO={1} ls",
            "watch -n {1} uptime",
            "echo sh -c {1}",
            "xargs -I {} sh -c 'echo {}'",
            "sh -c 'echo {other}'",
            "/restart {1}",
            "{1}",
            "",
        ] {
            assert_eq!(warn(step), None, "{step}");
        }
    }

    #[test]
    fn a_step_splits_as_a_shell_reads_it() {
        let parts = shell_parts("a 'b; c' && d \"e f\"|g");
        assert_eq!(parts, vec![vec!["a".to_string(), "'b; c'".to_string()], vec!["d".to_string(), "\"e f\"".to_string()], vec!["g".to_string()]]);
        assert!(shell_parts("  ").is_empty());
    }

    fn prod() -> Device {
        let mut d = Device::new("prod-2", device::Kind::Ssh);
        d.user = "deploy".into();
        d.variables = vec![("log_dir".into(), "/srv/api/logs".into()), ("unit".into(), "api.service".into())];
        d
    }

    #[test]
    fn text_in_braces_is_not_a_value() {
        let d = prod();
        assert_eq!(fill("git stash show stash@\\{1}", None, "", ""), "git stash show stash@{1}");
        assert_eq!(fill("echo \\{user} ${user} {user} {{user}} \\\\{1}", Some(&d), "", ""), "echo {user} ${user} deploy {{user}} \\{1}");
        // What is typed is not filled again, and a Device's own value ending in `\\` makes no text of the next.
        assert_eq!(fill("say {args}", Some(&d), "", "{1} {user}"), "say {1} {user}");
        let mut win = prod();
        win.variables = vec![("logs".into(), "C:\\logs\\".into()), ("api".into(), "{logs}{1}".into())];
        assert_eq!(fill("type {logs}{1} {api}", Some(&win), "", "a.log"), "type C:\\logs\\a.log C:\\logs\\a.log");
        assert!(!value_at_head("\\{1} x", "") && !value_at_head("${1} x", "") && value_at_head("{1} x", ""));
        assert_eq!(shell_runs_value("sh -c 'echo \\{1}'", ""), None);
    }

    #[test]
    fn fills_device_variables() {
        let d = prod();
        assert_eq!(fill_device("tail {log_dir}/app.log on {device} as {user}", Some(&d)), "tail /srv/api/logs/app.log on prod-2 as deploy");
        assert_eq!(fill_device("systemctl status {unit} {other}", Some(&d)), "systemctl status api.service {other}");
        assert_eq!(fill_device("tail {log_dir}", None), "tail {log_dir}");
    }

    #[test]
    fn package_is_the_first_of_several_apps() {
        let mut d = Device::new("pixel-7", device::Kind::Adb);
        d.set_app("com.a, com.b");
        assert_eq!(fill_device("am force-stop {package}", Some(&d)), "am force-stop com.a");
        d.set_app("com.only");
        assert_eq!(fill_device("am force-stop {package}", Some(&d)), "am force-stop com.only");
        // None: it stays, and the step says the Device has no package.
        d.set_app("");
        assert_eq!(fill_device("am force-stop {package}", Some(&d)), "am force-stop {package}");
    }

    #[test]
    fn device_variables_are_not_asked() {
        let d = prod();
        // `<log_dir>` comes first in the spec, yet the words typed go to `<service>` and `[n]`.
        let spec = spec_on("<log_dir> <service> [n]", Some(&d));
        assert_eq!(spec, "<service> [n]");
        assert_eq!(fill("grep {service} {log_dir}/*.log | tail -{n}", Some(&d), &spec, "api 5"), "grep api /srv/api/logs/*.log | tail -5");
        // Only what is left is needed: one word is enough here.
        assert_eq!(missing_value("tail", &spec, "api"), None);
        assert!(!needs_value(&spec_on("<log_dir>", Some(&d))));
        // Only the Device's own names go: another Device asks for them.
        assert_eq!(spec_on("<log_dir> <service>", Some(&Device::new("lab", device::Kind::Ssh))), "<log_dir> <service>");
        assert_eq!(spec_on("<log_dir> <user>", None), "<log_dir> <user>");
        assert_eq!(spec_on("<user> <service>", Some(&d)), "<service>");
        // A Device Variable is the user's value, not a word an agent passes.
        assert!(!value_at_head("{log_dir}/run.sh", &spec_on("<log_dir>", Some(&d))));
    }

    #[test]
    fn a_typed_value_does_not_take_a_variables_place() {
        let d = prod();
        let spec = spec_on("<log_dir>", Some(&d));
        assert_eq!(fill("ls {log_dir}", Some(&d), &spec, "/tmp"), "ls /srv/api/logs");
    }

    #[test]
    fn a_word_more_than_the_values_left_is_refused() {
        let d = prod();
        let full = "<log_dir> <service> <lines>";
        let run = vec!["grep {service} {log_dir}/app.log | tail -{lines}".to_string()];
        // prod-2 fills <log_dir>: the two words typed go to <service> and <lines>.
        assert_eq!(extra_words("tail", full, Some(&d), "api 50", &run), None);
        assert_eq!(extra_words("tail", full, Some(&d), "api", &run), None);
        // A word more (typed as the full spec reads): refused, naming what prod-2 fills.
        assert_eq!(extra_words("tail", full, Some(&d), "/tmp api 50", &run), Some("prod-2 fills <log_dir>: type /tail <service> <lines> · nothing ran".to_string()));
        // On a Device without the variable the same words are its values.
        assert_eq!(extra_words("tail", full, Some(&Device::new("lab", device::Kind::Ssh)), "/tmp api 50", &run), None);
        // Everything filled by the Device: nothing to type.
        assert_eq!(extra_words("ls", "<log_dir>", Some(&d), "/tmp", &["ls {log_dir}".to_string()]), Some("prod-2 fills <log_dir>: type /ls · nothing ran".to_string()));
        // `{args}` takes every word; `{1}` … `{9}` as far as they go.
        assert_eq!(extra_words("say", "", Some(&d), "a b c", &["echo {args}".to_string()]), None);
        assert_eq!(extra_words("ship", "<order>", None, "8816 eu", &["curl -d order={1} {2}".to_string()]), None);
        assert!(extra_words("ship", "<order>", None, "8816 eu x", &["curl -d order={1} {2}".to_string()]).is_some());
        // No Device fills a value: what the command takes.
        assert_eq!(extra_words("logs", "<service>", None, "api web", &["echo {service}".to_string()]), Some("/logs takes only <service>: type /logs <service> · nothing ran".to_string()));
        assert_eq!(extra_words("disk", "", Some(&d), "x", &["df -h".to_string()]), Some("/disk takes no value: type /disk · nothing ran".to_string()));
        assert_eq!(extra_words("disk", "", Some(&d), "", &["df -h".to_string()]), None);
        // Optional values take a word each too.
        assert_eq!(extra_words("tail", "<service> [n]", Some(&d), "api 5", &["tail -{n} {service}".to_string()]), None);
    }

    #[test]
    fn the_values_saved_devices_fill_are_named() {
        let mut p1 = prod();
        p1.name = "prod-1".into();
        let devs = vec![p1, Device::new("lab", device::Kind::Ssh), prod()];
        assert_eq!(filled_by("<log_dir> <service> [n]", &devs), vec![("<log_dir>".to_string(), vec!["prod-1".to_string(), "prod-2".to_string()])]);
        assert!(filled_by("<service>", &devs).is_empty());
        assert!(filled_by("", &devs).is_empty());
        assert_eq!(filled_by("[unit]", &devs[2..]), vec![("[unit]".to_string(), vec!["prod-2".to_string()])]);
    }

    #[test]
    fn a_command_not_for_this_device_says_why() {
        use crate::commands::model::{SetKind, Source};
        let d = prod();
        let c = |types: Vec<device::Kind>| TermCmd { name: "pull".into(), args: String::new(), about: String::new(), run: Vec::new(), key: String::new(), types, ask: false, from: Source::Built };
        assert_eq!(not_on(None, &c(vec![device::Kind::Telnet]), Some(&d)), Some("/pull runs nowhere: its Connection Types (Telnet) cannot run commands".to_string()));
        // ADB runs commands: a command for ADB only is not for this SSH Device, and says so.
        assert_eq!(not_on(None, &c(vec![device::Kind::Adb]), Some(&d)), Some("/pull runs only on ADB Devices: prod-2 is SSH".to_string()));
        // One with no type is for SSH and ADB, never for Serial, Telnet or Browser.
        for k in [device::Kind::Serial, device::Kind::Telnet, device::Kind::Browser] {
            assert!(not_on(None, &c(Vec::new()), Some(&Device::new("x", k))).is_some(), "{k:?}");
        }
        assert_eq!(not_on(None, &c(Vec::new()), Some(&Device::new("x", device::Kind::Adb))), None);
        assert_eq!(not_on(None, &c(vec![device::Kind::Ssh]), Some(&d)), None);
        assert_eq!(not_on(None, &c(Vec::new()), Some(&d)), None);
        let set = CmdSet { name: "ops".into(), file: "ops.toml".into(), kind: SetKind::Named, projects: Vec::new(), devices: vec!["prod-1".into()], here: true, made: true, cmds: Vec::new() };
        assert_eq!(not_on(Some(&set), &c(Vec::new()), Some(&d)), Some("ops runs only on prod-1: not on prod-2".to_string()));
        let every = CmdSet { devices: Vec::new(), ..set };
        assert_eq!(not_on(Some(&every), &c(Vec::new()), Some(&d)), None);
    }
}
