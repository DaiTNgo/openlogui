# Terminal engine for the Device Shell: libghostty-vt, alacritty_terminal, or a fix in nsh-base

## Question

nex runs on NSH, as log_nsh does, and draws its terminal with libghostty-vt. Can log_nsh do the same, and does that settle tickets 12, 13 and the missing Find, links and mouse of the Device Shell at once?

Read on 2026-12-24: nex at `0a7c4cfc`, `ghostty-vt` and `ghostty-vt-sys` 0.9.0, `alacritty_terminal` 0.26.0, `nsh-base` 0.11.0. **Source reading only: nothing was built, run or measured.** **[Inference]** marks conclusions.

## Two layers, not one

| Layer | Now | What it limits |
| --- | --- | --- |
| Engine: bytes to cells | nsh-base `VtEmulator`, wrapped by `kit::ansi::Lit` for the Theme's colors | 12 (combining accents), 13 (line drawing) |
| View: cells to screen, keys and mouse to bytes | nsh-base `Terminal` | Find, links, mouse, font size |

- The engine is replaceable today: the app already gives one through `TerminalEmulatorFactory` (`crates/log_nsh/src/lib.rs`).
- That does not bring Find, links or mouse. `TerminalRun` has text and style only, and `TerminalModes` has only application cursor and bracketed paste, so the view cannot learn of a link or a mouse mode.
- The view already groups zero-width characters with the one before them (`segments`, `term/mod.rs`), so an engine that keeps the accents should be enough for 12. **[Inference]**

## How nex does it

- It does not use nsh-base's `Terminal`. It has its own view, `NexTerminal`: `terminal.rs` 2170 lines, `paint.rs` 1267, `draw.rs` 621, `keys.rs` 394, `rows.rs` 249, tied to its session server and store.
- One canvas per row, redrawn only when libghostty says the row changed. Selection, search, mouse and key encoding come from libghostty.
- nex is MIT, so parts can be reused with its notice.

## Engines compared

| | libghostty-vt (`ghostty-vt`) | `alacritty_terminal` |
| --- | --- | --- |
| Language | Zig library with a Rust wrapper | Rust |
| License | Wrapper Apache-2.0, Ghostty MIT | Apache-2.0 |
| Age and use | First release 2026-10-08, latest 2026-11-14, about 30 thousand downloads | About 4 million downloads |
| macOS build | Prebuilt library downloaded by the build script (16.5 MB zip), checked by sha256 | Plain cargo |
| Windows MSVC build | Prebuilt (6.9 MB zip) only with `rust-lld` as linker and `GHOSTTY_VT_PREBUILT_MSVC=1`; otherwise Zig 0.17 | Plain cargo |
| Linux build | From source, needs Zig 0.17 | Plain cargo |
| Combining characters (12) | Grapheme clusters on by default | Kept per cell (`push_zerowidth`) |
| Line drawing (13) | Expected of the engine; not checked in its source | `configure_charset`, with a test |
| Search, mouse modes, links | Yes | Yes (`RegexSearch`, `SGR_MOUSE`, `hyperlink`) |
| Mouse and key encoding, selection gestures | Yes | Modes and selection only; encoding is ours |
| Threads | Handles are not `Send` | Not checked |

## Watch out for

- `rust-lld` would become the linker of the whole Windows app, not of the terminal alone.
- Clipboard writes by the program (OSC 52) are allowed by default in `ghostty-vt`. A Device could then set the user's clipboard: turn this off or ask.
- `Lit`'s colors (readable on the Theme's page) must be kept with either engine.
- Handles that are not `Send` are no obstacle: the factory returns `Box<dyn TerminalEmulator>` with no `Send` bound, so an emulator stays on the thread that made it. The comment beside the factory in `lib.rs` ("off the engine thread") does not match this and should be checked.

## Conclusion

**[Inference]** Do not take libghostty now. It works on NSH, but its gain is in a view of our own, which is the larger cost, and it adds a linker change on Windows and Zig on Linux.

1. For 12 and 13: a trial with `alacritty_terminal` behind `TerminalEmulatorFactory`, keeping nsh-base's `Terminal` and `Lit`'s colors. If the trial fails, fix nsh-base.
2. Closing a busy tab, multi-line paste and Copy/Paste in the menu depend on neither layer: they can start now.
3. Find, links, mouse and font size: one decision about the view, later. Compare extending nsh-base's `Terminal` with a view modeled on nex's; with a view of our own, look at libghostty again.

## Not verified

- App size, build time and memory with either engine.
- Speed of a canvas per row on the Windows 11 Cloud PC without a GPU.
- That a trial engine passes the byte-by-byte tests of 12 and 13.

## Sources

- https://github.com/huacnlee/nex (`.cargo/config.toml`, `CONTRIBUTING.md`, `crates/nex-core/src/emu.rs`, `ext/nex-native/src/`)
- https://crates.io/crates/ghostty-vt and https://crates.io/crates/ghostty-vt-sys (README, `build.rs`, `GHOSTTY.lock`)
- https://crates.io/crates/alacritty_terminal (`src/term/`)
- nsh-base 0.11.0, `src/term/emulator.rs` and `src/term/mod.rs`
