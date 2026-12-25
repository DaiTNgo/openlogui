# 01: `Router` does not forward `home_dir`

**Type:** task (bug)

**Status:** done, tests pass, on `claude/solid-review-bugs`, not merged

**Blocked by:** None

## Problem

`Remote::home_dir` has a default that answers `Err("… does not say where home is")` (`log_core/src/device/remote.rs:396`). `SshRemote` overrides it (`device/ssh.rs:671`, asks SFTP). `Router`, the `Remote` the app really uses, does not: it is the only one of the 45 methods it leaves out, so the default answers for every SSH Device.

`devices::go_home` (`log_nsh/src/devices/fileops.rs:187`) then falls back to `d.home()`: the Default Logs folder, or `/var/log/`. So **Home folder** in Device Files never opens the user's home on SSH.

No test sees it: `FakeRemote` implements `home_dir` (`device/fake.rs:1267`) and replaces the `Router` in tests.

Found by reading; not tried on a real SSH Device.

## What to build

- Forward `home_dir` in `impl Remote for Router`.
- A test that fails when `Router` leaves out any method of `Remote`, so the next one is caught. Simplest: read `remote.rs` with `include_str!` and compare the fn names of the trait with those of the impl (the repo already has tests that scan source). Methods left out on purpose go in a list in the test with the reason.

- [ ] Not tried on a real SSH Device: Home folder on an SSH Device opens the signed-in user's home
- [x] Removing any one forward from `Router` fails a test

## Done

`Router` forwards `home_dir`. `the_router_forwards_every_method` (`device/remote.rs`) compares the names in the trait and in the impl; with the forward taken out again it fails and names `home_dir`.
