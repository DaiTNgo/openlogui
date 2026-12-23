# 04: Android commands work on a Device with no stored app

**What to build:** the Logcat Apps field left the Device form, so a new Device has no `{package}`. A command that needs one takes the app of the open Logcat of that Device; with none (or several), it asks. A stored app of an older Device keeps being used.

**Blocked by:** None (needs branch `claude/adb-form-integ` in main first).

**Status:** done — Android commands take the open Logcat's app, else ask (fe83ef19) [code read 2026-12-23, not built or tested]

- [ ] With one app on the open Logcat, the command runs for it
- [ ] With no app or several, the user is asked which one
- [ ] A Device with a stored app behaves as now
