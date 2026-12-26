# Platform hard-codes in log_nsh / log_core (review 2026-12-14)

Scope: `crates/log_nsh` and `crates/log_core` (log_gpui is out of scope). Target that matters: the
Windows 11 Cloud PC (no GPU), besides macOS.

## Already fine (no ticket)

- log_core: every OS-specific bit is behind `cfg` with a Windows branch — file identity for live
  tail (`live/local.rs`), free disk space (`remote/estimate.rs`), home/user (`fs_util.rs`),
  agent pipes / Pageant (`remote/auth.rs`, `remote/server.rs`), local path kind (`local_path.rs`).
- log_nsh: config/cache folders per platform (`picker.rs` `config_dir_for`/`cache_dir_for`),
  fonts built into the binary (`fonts.rs`), MCP token file (`mcp/mod.rs`), no console window on
  Windows (`main.rs`), bench text engine per OS (`bench/frame_probe.rs`).
- Key *bindings* are cross-platform: `mod` / `cmd` means Ctrl off macOS (`log_core/src/keymap.rs`).
  Only the *labels* are Mac-only (ticket 01).
- `rsplit('/')` on remote paths, zip entries and remote shell commands (`device/ssh.rs`) is correct.
- The root `.cargo/config.toml` (CA bundle, `DEVELOPER_DIR`) is gitignored; only the `.example` is tracked.

## Tickets

- 01 Shortcut labels show ⌘⌥⇧ on Windows/Linux
- 02 "Finder" and "This Mac" in the UI on Windows/Linux
- 03 Tracked log_nsh Cargo config hard-codes `/Users/dnt` (+ CI notes)
- 04 nsh-platform features differ per OS
- 05 Local Recent glob name split on `/`
- 06 Title bar ignores the window controls on the right (Windows, Linux) — **gear and ⌘K under the caption buttons**
- 07 Title shows the launch folder's name when no `.logviewer/` is found
- 08 `com.example.lognsh` app id on Windows and Linux
- 09 Ctrl-click adds lines to the selection on macOS (log grid) — added 2026-12-18
- 10 Live tail on Windows never says "replaced" — added 2026-12-18
- 11 nsh CI checks the wrong nsh version and has no Linux job — added 2026-12-18
- 12 Files dropped on the window do not open on Windows — added 2026-12-25
- 13 Downloads keep names Windows cannot write — added 2026-12-25
- 14 Log Terminal: Windows PowerShell's policy can block the shell integration — added 2026-12-25
- 15 The Editor setting `code` is not found on Windows — added 2026-12-25
- 16 A Terminal Command's ⌘ key becomes the Win key on Windows — added 2026-12-25
- 17 The Open picker does not take network paths, `.\` or a quoted path — added 2026-12-25
- 18 Mac key signs still hard-coded in a few labels — added 2026-12-25
- 19 Off macOS the app's Ctrl shortcuts do nothing while a terminal has the keyboard — added 2026-12-25
- 20 Open a copy keeps names Windows cannot write, and reads the path back wrong — added 2026-12-25

## Title bar per platform (added 2026-12-14)

The window hides the system title bar and draws `title.rs`; nsh keeps the system's controls in it and
reports their widths in `title_bar()`. macOS: traffic lights left, `left` reserved — fine, also in
full screen. Windows: caption buttons right, `right` not reserved — ticket 06. Linux GTK: wherever the
decoration layout says, so both ends matter — ticket 06. The app sets no application menu, so the GPUI
menu bar nsh draws above the app on Windows/Linux does not appear (if a menu is ever added, it sits
above this custom bar: check then). Heights: 34 pt bar, controls centered by nsh — no change needed.

## Mobile (no ticket)

Not a target: `main.rs` refuses to build anywhere but macOS/Windows/Linux. If iOS/Android ever is one,
the list starts with: the bar ignores `safe_area` (it would sit under the status bar / notch), the UI
leans on hover and keyboard, `Platform::current()` maps everything not macOS/Windows to Linux paths.

## Same on every OS (review 2026-12-18)

Decision: keep each OS's own conventions (Finder/Explorer/Folder, This Mac/PC/Computer, ⌘ vs Ctrl labels,
⌘[ ⌘] ⌘R on the Mac vs Alt+← Alt+→ F5 elsewhere in the Devices list, ⌃C in the Terminal, PowerShell vs
`tee` sample, config folders), and fix only what breaks them: tickets 09–11.

Looked at and left as is:
- `ctrl+g` (Go to Time), `ctrl+l` (Clear), `ctrl+shift+l` (`/launch`) are ⌃ on the Mac too: ⌃G is
  Go to Line in common Mac editors, ⌃L clears a terminal there; ⌘G stays free for Find Next.
- Owner-only modes (`0o700` cache, `0o600` MCP token) are Unix-only; on Windows `%APPDATA%` and
  `%LOCALAPPDATA%` are already per-user by their ACLs.
- `process_limit()` is a fixed 8192 on Windows: it has no small per-process handle limit.

## What works on macOS and not on Windows (review 2026-12-25)

Read in the source, log_nsh and nsh 0.11.0's Windows backend; nothing was run on Windows. Tickets 12–20; 12–20 are built, 14 waits for a run on Windows.
The Windows job of `.github/workflows/nsh.yml` is `continue-on-error` and says it has not run, and
`log_core/tests/terminal_windows.rs` says the same, so no test guards these yet.

Looked at and left as is:
- The menu bar is macOS only (`shell/app_menu.rs`), as `.scratch/app-menu/README.md` decided.
- Closing the window ends the app off macOS.
- Stop in the Log Terminal, when Ctrl+C is not enough, kills only the command on macOS; on Windows the
  whole Job Object goes and a new shell starts in the same folder, so its variables are lost. The app says so.
- Selection by Ctrl-click, Shift + wheel, the menu on selected text, live tail's file identity, the SSH agent
  and ProxyCommand each have a Windows branch that reads right.

## Second look at Windows (review 2026-12-26)

Read in the source, log_nsh, log_core, log_mcp and nsh 0.11.0's Windows backend; nothing was run on Windows. Tickets 21–25. All are built.
Two bugs the user met on Windows came first: text could not be selected in a log cell (nsh's Windows
`selectable_view.rs` finds only the texts inside a selectable view, not the view itself: `kit::selectable_area`),
and the ⋯ menu of a Log Space closed at once (`kit::overlay::native_menu`, in main since 2026-12-25).

Looked at and left as is:
- The menus still opened with `popup_menu` (Keymap, Plugins, the Log Format editor, the SSH key picker): their
  buttons do not depend on hover, so opening the menu does not remove them.
- The secondary click on selectable text takes the same rule on Windows as on macOS (`context_menu_target`).
- Reading a file while it is written or rotated, its identity, free disk space, starting the browser, ending the
  shell's processes: each has a Windows branch that reads right.
- The compiled plugin's cache file is named by its content, so one in use is not written over.
- Drags: the Column Resize Handle and the splitters (docks, Bottom View, its columns) stay in the tree while held,
  so nothing cancels them; groups of the Bottom View, spaces, files and Highlight Rules use nsh-core's drag and drop, the same
  code on every OS; Bookmark cards move by mouse-enter, which Windows still sends while a button is held.
  Windows has no closed hand: a dragged tab shows the four arrows.
