# Device Shell and Terminal shell: stability

**Goal:** the Device Shell and the Terminal's `!` shell start, end, reconnect and close predictably on a real Device.

From the research of 2026-12-24, sliced again the same day. The libraries (`russh` for SSH and the PTY, `nsh-base`'s `Terminal` for the screen) stay: the faults of 02–11 and 14–17 are in how the app joins them. 12 and 13 are in the emulator itself, and 12 tries another one.

**Evidence:** only the start line of 02 was run (csh and tcsh, locally). The other faults were found by reading the code and are not reproduced yet: start with a failing test. If it cannot be made to fail, say so in the ticket instead of changing code.

**Decided 2026-12-24 by the user:** Files following the Shell's folder stays. The Terminal gets a shell of its own on ADB too, as `CONTEXT.md` says (11). `alacritty_terminal` is tried for 12 and 13; libghostty is not taken now (`docs/research/terminal-engine-libghostty-vs-alacritty.md`).

**Later, one decision:** Find, links, the mouse and the font size all need changes in the view (nsh-base's `Terminal`, or one of our own). No tickets yet.

**Not here:** the Log Terminal's own code, Files inside a container and the mouse (known limits, listed in 07), fish/csh support for the Terminal's `!` shell (each line runs on its own there, on purpose).

## Tickets

Device Shell first:

| # | What | Blocked by |
|---|------|------------|
| 01 | The Device Shell runs over a real sshd in a test | — |
| 02 | It starts with any login shell, and a refusal is shown | 01 |
| 03 | Coming back to the tab types nothing into the shell | — |
| 04 | SSH: `exit` ends it, a lost connection reconnects | 01 |
| 05 | ADB: `exit` ends it, an unplugged device reconnects | 04 |
| 06 | A flood of output stays bounded, and ⌃C works | 01 |
| 07 | By hand on real Devices (`ready-for-human`) | 02–06, 14–17 |
| 14 | Enter starts it again whenever there is no Shell | 04 (05 for ADB) |
| 15 | Ending a Shell with a running command asks first | 01 |
| 16 | Pasting several lines asks where they would run at once | — |
| 17 | Copy and Paste in the right-click menu | 16 (Clear's part: 15) |

Then the Terminal:

| # | What | Blocked by |
|---|------|------------|
| 08 | Closing a Log Space ends its running `!` command | — |
| 09 | After a reconnect, `!` lines keep their state at once | — |
| 10 | A flood in the Terminal and in Terminal Commands stays bounded | 06 |
| 11 | The Terminal's own shell on ADB | 08, 09 |

Then what the screen shows (nsh-base's emulator, so every terminal of the app):

| # | What | Blocked by |
|---|------|------------|
| 12 | Accents sent as separate characters are kept (trial of `alacritty_terminal`) | — |
| 13 | Boxes of the old line drawing set show as boxes | 12 |

## Rules for every ticket

- No `cargo build` / `check` / `run`; only the related tests, through `scripts/agent-cargo.sh` (AGENTS.md).
- `scripts/check_layout.sh` before a commit.
- The working tree had many uncommitted changes on 2026-12-24, so line numbers may move: search by the function name.
