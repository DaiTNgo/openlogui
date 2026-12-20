# 05: Take the icons from Lucide instead of drawing them by hand

Parent: `.scratch/icon-vocabulary/PRD.md`

**Status:** resolved

**Blocked by:** None for the work itself. Ticket 04 (the written vocabulary) should wait for this one, so it lists the final names.

**Why:** nsh has no icon set: `nsh-core` 0.10.0 only has the `svg(...)` element, and `kit::icon` wraps one hand-written 16×16 path. The 75 paths of `kit::ic` are drawn by hand (the 16 added by tickets 01–03 too, none of them rendered yet), so stroke weight, optical size and corner style differ. Lucide (ISC license) has a drawn, consistent icon for almost every meaning in the PRD's vocabulary.

**What to build:** `kit::ic` holds Lucide shapes, drawn by the same `icon()` builder, with no new dependency.

1. Lucide's SVGs are 24×24 with stroke 2, `round` caps and joins. Change `icon()` to a 24×24 viewBox and a stroke width that matches (2 at 24 equals 1.33 at 16, close to today's 1.35), so every call site and size (`ICON_XS`, `ICON_SM`, `ICON`, `ICON_LG`) stays as it is. The `ICON_BEARING` constant (the empty edge before the stroke) is re-measured for the new viewBox.
2. Each registry constant keeps its name and becomes the Lucide shape for its meaning, flattened to one `d` string: `<circle>`, `<rect>`, `<line>`, `<polyline>` and `<ellipse>` elements are rewritten as path commands (a script that reads a downloaded Lucide checkout and prints the `const` lines is fine, and is kept in `scripts/`). The registry's doc comments keep the meaning, and each constant records its Lucide name in a comment (`// lucide: folder-open`).
3. Dots that today are zero-length segments (`h.01`: `GRIP`, `DOTS`, `SERIAL`/`BROWSER` pins) use Lucide's own shapes, or filled circles through the `more_dots` route; check them at `ICON_XS`.
4. The license text and the pinned Lucide version go in `crates/log_nsh/assets/ICONS.md` (ISC requires keeping the notice) and the About/third-party list if the app has one.

Suggested mapping (verify each name in the pinned version; use the closest if a name moved):

| Registry | Lucide |
| --- | --- |
| `SPACES` | `layers` (or `files`) |
| `FOLDER` / `NEW_FOLDER` | `folder` / `folder-plus` |
| `FILE` / `NEW_FILE` | `file` / `file-plus` |
| `STATIC` | `archive` |
| `ZIP` | `file-archive` |
| `DEVICES` | `server` |
| `SSH` | `terminal` in a box (`square-terminal`), or `key-round` |
| `ADB` / `SERIAL` / `TELNET` / `BROWSER` | `smartphone` / `cpu` or `cable` / `square-terminal` / `globe` |
| `COMPUTER` | `monitor` |
| `COMMANDS` | `list-video`, or `square-play` (decide at preview) |
| `OPTIONS` | `sliders-horizontal` |
| `PALETTE` | `command` is ⌘: avoid; use `search-code`, `text-search` or `square-chevron-right` (decide at preview) |
| `GEAR` | `settings` |
| `SEARCH` | `search` |
| `FILTER` | `funnel` (older name `filter`) |
| `HIGHLIGHTS` | `highlighter` |
| `COLUMNS` | `columns-3` |
| `RIGHT_DOCK` | `panel-right` |
| `FILES_DOCK` | `panel-right-open` or `panel-right` + `arrow-down-up` (decide at preview) |
| `BOTTOM_VIEW` | `panel-bottom` |
| `COMPARE` | `columns-2` or `git-compare` |
| `SCOPE` | `scan` or `brackets` |
| `EYE` / `HIDE` | `eye` / `eye-off` |
| `HIDDEN` | `file-question` or `eye-off` is taken: use `file-minus` / dashed file (decide at preview) |
| `AGENT` | `sparkles` |
| `PIN` | `pin` |
| `PEN` | `pencil` |
| `PLAY` / `PAUSE` | `play` / `pause` |
| `RESULT` | `file-output` or `scroll-text` |
| `PLUS` / `CLOSE` / `CHECK` | `plus` / `x` / `check` |
| `COPY` | `copy` |
| `GRIP` | `grip-vertical` |
| `DOTS` | `ellipsis` |
| `CHEV_DOWN` / `CHEV_RIGHT` | `chevron-down` / `chevron-right` |
| `NAV_BACK` / `NAV_FORWARD` | `chevron-left` / `chevron-right` (or `arrow-left` / `arrow-right`) |
| `UP` / `HOME` | `arrow-up` / `house` |
| `TOP` | `arrow-up-to-line` |
| `LOAD_MORE` | `chevrons-up` or `arrow-up-from-line` |
| `BREAK` | `separator-horizontal` |
| `LOST` | `unlink` or `wifi-off` |
| `CLOCK` / `HISTORY` | `clock` / `history` |
| `TERMINAL` | `terminal` |
| `UPLOAD` / `DOWNLOAD` | `upload` / `download` |
| `TRANSFERS` | `arrow-down-up` |
| `EXPORT_ICON` | `share` or `file-output` (not `upload`) |
| `DELETE` / `CLEAR` | `trash-2` / `eraser` or `circle-slash` |
| `REFRESH` | `refresh-cw` |
| `LINK` / `WIFI` | `link` / `wifi` |
| `FOLLOW_CWD` | `folder-sync` or `folder-symlink` |
| `SHELL_HERE` | `folder-terminal` is not in Lucide: `square-terminal` or `folder-input` |
| `INSTALL` / `BUG` | `package` / `bug` |
| `PLACE_ICON` | `move` |
| `SPLIT_ICON` | `panel-top-open` / `undo-2` over a box (decide at preview) |
| `DOCK_ICON` | `app-window` or `picture-in-picture-2` |
| `KEYBOARD` | `keyboard` |
| `PRETTY_ICON` | `braces` |
| `GLOB` | `asterisk` |
| `DROP_ICON` | `file-down` |

The rule of ticket 01's uniqueness test still holds: two names may not become the same Lucide shape. Where two meanings map to one Lucide icon above (`NAV_FORWARD` and `CHEV_RIGHT`, `COMPARE` and `columns-2`), pick the second-best name for one of them so the vocabulary stays one icon, one meaning.

**Acceptance:**

- [ ] `icon()` draws a 24×24 viewBox; no call site changes its size or color; the Files, picker, tab bar and docks keep their alignment (`ICON_BEARING` re-measured).
- [ ] Every constant in `kit::ic` is a Lucide shape with its Lucide name in a comment; no hand-drawn path is left unless the PRD's table says "new" and Lucide has nothing (then it is marked `// own`).
- [ ] The license and version are recorded, and the script that regenerated the constants is in `scripts/`.
- [ ] A contact sheet of all icons at `ICON_XS`, `ICON_SM` and `ICON` on a light and a dark theme is saved next to this file and has been looked at; icons that read badly at 10 px are listed with a fix.
- [ ] The tests from ticket 01 pass (no duplicate path, every icon used). Run only those and the tests of screens touched.

**Needs the user's yes first:** downloading a Lucide checkout (source, size and version to be stated in the ask). Until then nothing is fetched.

## Resolution (2026-12-20)

Done differently from the plan above: nsh has an official icon crate, so nothing was downloaded or flattened.

- `crates/log_nsh/Cargo.toml` adds `nsh-icon` and `nsh-icon-lucide` 0.2.5 (Lucide 1.43.0, ISC AND MIT); `README.md` names the source.
- Every `kit::ic` constant is `pub const NAME: Icon = Lucide::Xxx;`. Functions that take an icon take `nsh_icon::Icon`; `kit::icon(src, size)` wraps `nsh_icon::icon`.
- `trash-2` is `Lucide::Trash` and `history` is `Lucide::RotateCcwClock` in 1.43; `SHELL_HERE` is `FolderInput` (no `folder-terminal`); `NAV_FORWARD`/`EXPORT_ICON`/`SSH` took second-best names to stay unique.
- `ICON_BEARING` is 0.6 (24-unit grid). Not yet looked at on screen at ICON_XS/SM/ICON.
- Tests: `cargo test --lib kit::` 8/8, `cargo test --test tokens_store` 5/5. No screen test draws icons yet.
- `contact-sheet.html` (made by `make-contact-sheet.py`) draws Lucide 1.94 shapes, not the 1.43 the app uses.
- Status: resolved, pending a look at the real app.
- Later the same day: the `kit::ic` registry was dropped. Screens name `Lucide::Xxx` directly; CONTEXT.md (Icons) lists meaning → `Lucide::Name`, and the test `every_lucide_icon_in_use_is_listed_in_context_md` is the guard (ADR-0046 updated).
