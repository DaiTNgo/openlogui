# 15: The Editor setting `code` is not found on Windows

Status: resolved (unit tests pass, not run on Windows)
Priority: high

**Problem:** `devices/edit.rs` `open_with` runs the Editor setting with `std::process::Command::new(&program)`. The setting's own help suggests `code` and `subl` (`log_core/src/prefs.rs:154`), but VS Code puts `code.cmd` on the PATH of Windows, and Rust's `Command` only adds `.exe` to a bare name. Edit… then says "Could not open …: code: program not found". On macOS `code` works.

It also starts the program without `CREATE_NO_WINDOW`, so a `.cmd` would flash a console window (`adb/program.rs` and `proxy_command.rs` already set it).

**What to build:** On Windows find a bare name on the PATH with `PATHEXT` (`.com`, `.exe`, `.bat`, `.cmd`) and run the full path found; Rust quotes the arguments of a `.cmd` safely itself. Set `CREATE_NO_WINDOW`.

- [ ] `code`, `code --wait` and `"C:\Program Files\…\Code.exe"` open the file on Windows, a path with spaces too
- [ ] No console window shows
- [x] macOS and Linux unchanged; the lookup is a function with PATH and PATHEXT as parameters, unit-tested on every OS

Found by reading the source on 2026-12-25; not reproduced on Windows.

**Done 2026-12-25:** `devices/edit.rs` `windows_program`. `CREATE_NO_WINDOW` is set for `.cmd` / `.bat` only: with it an editor that runs in a console (`vim.exe`) would open with no window at all. Unit tests take the platform as a parameter; nothing was run on Windows, so the boxes left open need a look there.
