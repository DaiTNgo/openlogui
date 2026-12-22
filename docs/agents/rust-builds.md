# Rust builds across worktrees

Each worktree used to get its own `target/` (30–50 GB each, rebuilt from scratch), which
loaded the machine and the disk. One shared target dir fixed that, but cargo locks it, so
every agent waited for every other.

## Build slots (agents, macOS)

```bash
scripts/agent-cargo.sh cargo test -p log_core --test <name>
../../scripts/agent-cargo.sh cargo nextest run --test <name>   # from crates/log_nsh
```

- There are 3 slots in `~/.cargo-targets.noindex/slots`; one command at a time holds each,
  and a fourth waits. Each gets 4 build jobs and 4 nextest threads (12 cores).
- A worktree gets its last slot back when that is free, which reuses its incremental build.
  In another slot, the third-party crates are there; this repo's crates are built again.
- A new slot is an APFS clone (`cp -c`) of the shared dir, without `incremental` and without
  this repo's crates: seconds, and almost no disk until the slot differs.
- A slot that fails with a broken third-party artifact (cloned while it was being built):
  delete `slots/slot-N`, the next command clones it again.
- The script sets `CARGO_TARGET_DIR` itself, so do not set it (or `LOG_NSH_TARGET_DIR`).
- A branch without the script can call the main checkout's copy by its absolute path.

## Shared target dir (by hand)

```bash
source scripts/cargo-env.sh        # in every worktree, once per shell
cargo test -p log_core --test <name>
```

- `CARGO_TARGET_DIR` is `~/.cache/log_gpui/target`, seeded from the main checkout with an APFS
  clone (`cp -Rc`), so third-party crates are not rebuilt.
- Cargo locks the target dir while it builds, so concurrent worktrees queue.
  If a build says "Blocking waiting for file lock", wait.
- `CARGO_BUILD_JOBS` defaults to 4 (override by exporting it first).
- `crates/log_nsh` is a separate workspace: run its commands with
  `CARGO_TARGET_DIR="$LOG_NSH_TARGET_DIR"`.
- Never run `cargo clean` while other worktrees build; to reclaim space, delete a worktree's
  stale `target/` (gitignored), a slot, or the shared dir (a full rebuild follows).
- Run only the tests of what you changed (no full suite).

## sccache

`brew install sccache` (done on this machine). `cargo-env.sh` turns it on (`RUSTC_WRAPPER`,
cache in `~/.cache/sccache`, 30 GB) and sets `CARGO_INCREMENTAL=0`, because sccache cannot cache
incremental builds. With the shared target dir most of the win is already there; sccache adds
reuse after a `cargo clean` or a feature change, and workspace crates hit only when the path of
the source is the same. Check it with `sccache --show-stats`. For a quick edit-compile loop in
one worktree, `unset RUSTC_WRAPPER CARGO_INCREMENTAL` to get incremental builds back.
