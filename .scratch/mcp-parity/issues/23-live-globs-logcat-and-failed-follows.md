# 23: Live: small bugs found on the way

**Type:** AFK. **Status:** done, in local main (2026-12-25). **Blocked by:** None.

Found on 2026-12-25 by reading the code for tickets 05-13; none reproduced yet. First a failing test for each.

- [x] A file taken out of a Live Glob that is still watched comes back at the next scan (5 s): `scan_glob` in `live/picker.rs` skips only files followed now. The user's menu does the same.
- [x] `sources_devices` in `live/lifecycle.rs` leaves out `SourceSpec::Logcat`: a Dormant Logcat tab does not count as using its Device, which may be disconnected early. (No test of its own.)
- [x] `workspace.open_remote` (live) and `devices.follow_logcat` answer success with `space: null` when following fails at once; only the status bar says why.
- [x] `log_format.new`, `log_format.edit` and `log_format.set_reader` return the format's `id`, which takes the place of the Command's own `id` in the answer of `run_command`.
