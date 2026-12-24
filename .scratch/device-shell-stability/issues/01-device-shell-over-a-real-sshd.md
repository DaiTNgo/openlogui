# 01: The Device Shell runs over a real sshd in a test

**Status:** ready-for-agent

**Blocked by:** None (can start immediately)

## What to build

One command starts a throwaway sshd, and a test opens a Device Shell on it with bash, types a command and reads its output. The tickets after this one add their cases here.

Why: the UI tests use `FakeRemote`, whose shell is written in Rust. It cannot show a wrong shell syntax, a PTY's echo, the order of the end of output and the exit status, or a dropped TCP connection. No test was found that opens a Device Shell or a Terminal shell over the test sshd.

- Start from `scripts/ssh-test-env.sh`, with a folder and port of its own (`SSH_TEST_DIR`, `SSH_TEST_PORT`): other sessions share the defaults. Skipped when `SSH_TEST_DIR` is unset, as the other sshd tests.
- **Login shell per test**, without touching the user's account: a throwaway key whose `authorized_keys` line has a `command=` that hands `$SSH_ORIGINAL_COMMAND` to the shell wanted, with `SHELL` set for it. Quoting may need a small wrapper script.
- **A Server with no SFTP:** an sshd config without its `Subsystem sftp` line.
- **A connection that breaks:** a small TCP proxy in the test between the app and sshd, which can cut, hang (no bytes, no close) and come back.

## Done when

- [ ] The command that runs it is written in this file.
- [ ] bash: the Shell starts, `echo` works, a resize reaches the Device (`stty size`).
- [ ] Each of the four parts above has one small test that shows it works.
- [ ] A shell that is not installed is reported as skipped by name, not passed silently.
