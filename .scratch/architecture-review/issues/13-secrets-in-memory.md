# 13: Secrets kept in memory for the whole run; adb pair code on argv

**Type:** task

**Status:** needs-triage

**Blocked by:** None

## Problem

- `typed_secrets: HashMap<String, String>` (`log_core/src/remote/hub.rs:97`) holds typed passwords for the whole run; each lookup clones the string (`hub.rs:215, 230-236`); `remove` does not zero it. `wipe()` (`remote/auth.rs:44`) covers only the auth path.
- `adb pair <addr> <code>` (`adb/program.rs:289`) puts the pairing code on argv, visible in `ps` while it runs, against the comment that it is "never written anywhere".

## What to build

- Store typed secrets as `secrecy::SecretString` (or `Zeroizing<String>`), hand out borrows, zero on remove and on Device close.
- Feed the pairing code on stdin (adb prompts for it when it is omitted).

- [ ] No `String` clone of a typed secret outlives its use
- [ ] The pairing code is not on any command line
