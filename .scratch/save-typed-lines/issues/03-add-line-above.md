# 03: Add line above

**What to build:** lines that belong together are saved as one command: each press of "Add line above" takes one more `!` line, colored in the console. No mode, no list to choose from.

**Blocked by:** 02

**Status:** done

- [x] "Add line above" stands between Save and ×. A press adds the nearest `!` line above the ones taken; the name stays, and so does the focus in the field
- [x] Passed over: `/` commands, `cd …` alone, lines that failed or were stopped, lines that ran on another Device
- [x] With none left the button is disabled, and its tooltip says "No earlier line to add"
- [x] Taken lines are colored as the first one, the added ones with a × ("Leave this line out") at the end. The line the row belongs to has none
- [x] Saved as **one** step, in the order typed, joined with ` && `: `cd ~/app && export TAG=v2.4 && ./deploy.sh staging`. So `export`, `source` and the folder reach the lines after them, and the first failure stops the rest
- [x] The folder comes first, as in ticket 01, and again only before a line typed in another folder than the one before it
- [x] A line that cannot be followed by `&&` (it ends with `&`, `|` or `\`, has an unquoted `#` comment or a here-document) is not joined: it is passed over like the others. As the row's own line, the last one, it is fine
- [x] A line with `;` or `||` keeps its meaning when joined: put in `{ …; }`
- [x] Nothing in the row explains any of this
- [x] Unit tests for the joined text: two folders, `export`, `;`, `||`, each kind that cannot be joined, `#` and `&` inside quotes. A headless test adds two lines over a failed one, leaves one out, saves and reads `commands.toml`

## Comments

2026-12-25. Frame 3 of the design. Known and accepted: an alias made in an added line may not work in the lines after it, since a shell reads the whole joined line before it runs any of it. It is not said in the UI.

One step is chosen over one step per line because steps do not share a shell. Its price is a long line in Script.

2026-12-25. Done: `terminal/step.rs` writes the step, `live/console/save_row.rs` takes the lines. Settled while building:

- "Another folder than the one before it" is judged by where the line before **ended** (`Typed::ended_in`), so after `cd sub && make` the folder is written again only when it is needed. Going back to the home folder is `cd ~`.
- The `{ …; }` is used also when only the folder comes before a line: `cd ~/app && a || b` would run `b` in the home folder when `~/app` is not there. A line saved alone in the home folder stays as typed.
- A comment at the end of the last line is dropped only when the line needs the `{ …; }`, which it would hide.
- A line left out is passed over only while a line above it is taken: when it was the highest one, the next press takes it again.
- An added line the console drops past its limit is no longer saved.

Not looked at in the app, light or dark.
