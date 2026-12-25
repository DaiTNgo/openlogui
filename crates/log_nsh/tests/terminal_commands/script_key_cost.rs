//! What typing in a command's Script costs on the UI thread (ticket 05 of
//! `.scratch/effect-listeners`), once a moment after the last key: the file written with a full disk flush, and every commands file
//! read again (`diagnostics::probe::take_spans`). Per number of Sets, each of 20 commands.
//!
//! A probe, not a check: ignored, run by hand from `crates/log_nsh`:
//!
//! ```sh
//! ../../scripts/agent-cargo.sh cargo nextest run --features testing --test terminal_commands --run-ignored all --no-capture script_key_cost
//! ```

use crate::command_dialogs::{Setup, press, read, settle, setup, type_in};
use log_nsh::diagnostics::probe::take_spans;

#[test]
#[ignore]
fn script_key_cost() {
    let _serial = crate::serial();
    let Setup { mut app, root, proj, cfg } = setup("key_cost");
    press(&mut app, "cmds-row-deploy");
    for sets in [1usize, 10] {
        for s in 1..sets {
            let cmds: String = (0..20).map(|i| format!("\n[[command]]\nname = \"job-{s}-{i}\"\nabout = \"Runs job {i}\"\nrun = [\"cd /srv/app\", \"./job.sh {i} --verbose\"]\n")).collect();
            std::fs::write(cfg.join(format!("command-sets/set-{s}.toml")), format!("projects = [\"{}\"]\n{cmds}", proj.display())).unwrap();
        }
        settle(&mut app, 2500);
        type_in(&mut app, "cmd-script", "x");
        // Its own write is over before the count starts.
        settle(&mut app, 500);
        take_spans();
        let typed = "journalctl -u api -n 50 --no-pager";
        app.type_text("id:cmd-script", typed).unwrap();
        settle(&mut app, 500);
        assert!(read(&cfg.join("commands.toml")).contains("--no-pager"), "what was typed is in the file");
        let spans = take_spans();
        for name in ["commands.key_put", "commands.key_reload"] {
            let mut v: Vec<f64> = spans.iter().filter(|s| s.0 == name).map(|s| s.1.as_secs_f64() * 1000.0).collect();
            v.sort_by(f64::total_cmp);
            println!("[{sets} Sets] {name:<20} {} runs for {} keys  median {:.3} ms  p95 {:.3} ms  worst {:.3} ms", v.len(), typed.len(), v[v.len() / 2], v[v.len() * 95 / 100], v[v.len() - 1]);
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}
