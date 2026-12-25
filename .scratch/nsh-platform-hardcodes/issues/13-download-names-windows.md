# 13: Downloads keep names Windows cannot write

Status: resolved (unit tests pass, not run on Windows)
Priority: high

**Problem:** A downloaded file gets its remote name as it is: `log_core/src/remote/download.rs` `download_names`, `log_nsh/src/devices/transfers.rs` `targets_numbered`, and `devices/xfer.rs` `download` (`to.join(base(f))`, and `root.join(rel)` for a folder). `app-2026-12-25T10:00:00.log` is common on servers; on Windows `:` is refused or names an alternate data stream, so the download fails or the text lands in a hidden stream of `app-2026-12-25T10`. Also `? * " < > |`, a trailing dot or space, and `CON`, `NUL`.

The app already has the rule: `log_core/src/unpack.rs` `clean_part` / `safe_rel_path` (Archives). Edit… (`devices/edit.rs` `safe`) and `live/copy_one_file.rs` `file_safe` each have a partial one.

**What to build:** Give downloads the names of `safe_rel_path` for the platform. Clean before looking for a free name, and compare names without case on Windows (`App.log` and `app.log` are one file there).

- [x] On Windows `a:b.log` is saved as `a_b.log`, `NUL.txt` as `NUL_.txt`; two names that become one get different files
- [x] A folder download cleans each part; the remote path asked for is unchanged
- [x] macOS and Linux names unchanged
- [x] Unit tests with the platform as a parameter

Found by reading the source on 2026-12-25; not reproduced on Windows.

**Done 2026-12-25:** `unpack::local_file_name` / `name_key` and `remote::download::local_paths`; used by `download_names`, `targets_numbered`, Download to…, a folder download and the agents' check. Open a copy has the same fault and is ticket 20. Unit tests take the platform as a parameter; nothing was run on Windows.
