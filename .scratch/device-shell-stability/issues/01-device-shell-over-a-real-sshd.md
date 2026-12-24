# 01: The Device Shell runs over a real sshd in a test

**Status:** built, not run

**Blocked by:** None (can start immediately)

## What to build

One command starts a throwaway sshd, and a test opens a Device Shell on it with bash, types a command and reads its output. The tickets after this one add their cases here.

Why: the UI tests use `FakeRemote`, whose shell is written in Rust. It cannot show a wrong shell syntax, a PTY's echo, the order of the end of output and the exit status, or a dropped TCP connection. No test was found that opens a Device Shell or a Terminal shell over the test sshd.

- Start from `scripts/ssh-test-env.sh`, with a folder and port of its own (`SSH_TEST_DIR`, `SSH_TEST_PORT`): other sessions share the defaults. Skipped when `SSH_TEST_DIR` is unset, as the other sshd tests.
- **Login shell per test**, without touching the user's account: a throwaway key whose `authorized_keys` line has a `command=` that hands `$SSH_ORIGINAL_COMMAND` to the shell wanted, with `SHELL` set for it. Quoting may need a small wrapper script.
- **A Server with no SFTP:** an sshd config without its `Subsystem sftp` line.
- **A connection that breaks:** a small TCP proxy in the test between the app and sshd, which can cut, hang (no bytes, no close) and come back.

## Done when

- [x] The command that runs it is written in this file.
- [ ] bash: the Shell starts, `echo` works, a resize reaches the Device (`stty size`).
- [ ] Each of the four parts above has one small test that shows it works.
- [ ] A shell that is not installed is reported as skipped by name, not passed silently.

## Comments

**2026-12-24.** Built, **not compiled and not run** (parallel agents write code only).

```sh
eval "$(SSH_TEST_DIR=/tmp/log_nsh_shell_sshd SSH_TEST_PORT=2322 scripts/ssh-test-env.sh start)"
scripts/agent-cargo.sh cargo nextest run -p log_core --test device_shell_sshd --success-output immediate
scripts/ssh-test-env.sh stop
```

- `crates/log_core/tests/device_shell_sshd.rs` uses the app's own `SshRemote`, not only `RemoteSession`.
- **Login shell:** `scripts/ssh-test-env.sh` makes `key_<shell>` for sh, bash, zsh, dash, csh, tcsh and fish; the forced command is `as-shell <home> <shell>`. HOME is a folder of the test, so no rc or history file of the user is read or written. `key_nologin` is an account that is refused.
- **No SFTP:** a second sshd on the port + 1 (`SSH_TEST_NO_SFTP_PORT`).
- **A connection that breaks:** `Net` in the test file (`cut`, `hang`, `back`).
- A shell not installed is named by the script when it starts and by the test (`SKIPPED: fish is not installed`), on stderr. On this Mac only fish is missing.

Tests: `bash_starts_runs_a_command_and_hears_a_resize`, `each_key_signs_in_with_its_login_shell`, `a_server_without_sftp_lists_nothing_and_runs_commands`, `a_connection_can_be_cut_hung_and_brought_back`.
