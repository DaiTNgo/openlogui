# 17: The Open picker does not take network paths, `.\` or a quoted path

Status: resolved (unit tests pass, not run on Windows)
Priority: medium

**Problem:** `log_core/src/files/picker.rs` `is_local` knows `/`, `~`, `./` and `C:`. On Windows:

- `\\server\share\logs` and `.\logs` are not local, so the picker takes them for a server.
- Explorer's Copy as path gives `"C:\logs\app.log"` with quotes: not local either.
- `live/open_picker/back.rs` `up_name` splits on `/` and `:` only: the `..` row says `\logs\app` where it should say `app`, and from `C:\logs` the way up is written `C:\/`.

**What to build:** Take these forms on Windows (platform as a parameter, as `glob_name_on` does), take off one pair of quotes around the whole text on every OS, and split `up_name` by the platform's separators.

- [ ] Each form above lists or opens on Windows
- [x] On macOS and Linux a name with `\` keeps its meaning
- [x] Unit tests for both platforms

Found by reading the source on 2026-12-25; not reproduced on Windows.

**Done 2026-12-25:** `picker::is_local`, `unquoted`, `ends_in_sep`; `up_name` / `up_text` in `open_picker/back.rs`. Unit tests take the platform as a parameter; nothing was run on Windows, so the boxes left open need a look there.
