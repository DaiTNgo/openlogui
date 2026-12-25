# 03: Add line above

**What to build:** lines that belong together are saved as one command: each press of "Add line above" takes one more `!` line, colored in the console. No mode, no list to choose from.

**Blocked by:** 02

**Status:** ready-for-agent

- [ ] "Add line above" stands between Save and ×. A press adds the nearest `!` line above the ones taken; the name stays, and so does the focus in the field
- [ ] Passed over: `/` commands, `cd …` alone, lines that failed or were stopped, lines that ran on another Device
- [ ] With none left the button is disabled, and its tooltip says "No earlier line to add"
- [ ] Taken lines are colored as the first one, the added ones with a × ("Leave this line out") at the end. The line the row belongs to has none
- [ ] Saved as **one** step, in the order typed, joined with ` && `: `cd ~/app && export TAG=v2.4 && ./deploy.sh staging`. So `export`, `source` and the folder reach the lines after them, and the first failure stops the rest
- [ ] The folder comes first, as in ticket 01, and again only before a line typed in another folder than the one before it
- [ ] A line that cannot be followed by `&&` (it ends with `&`, `|` or `\`, has an unquoted `#` comment or a here-document) is not joined: it is passed over like the others. As the row's own line, the last one, it is fine
- [ ] A line with `;` or `||` keeps its meaning when joined: put in `{ …; }`
- [ ] Nothing in the row explains any of this
- [ ] Unit tests for the joined text: two folders, `export`, `;`, `||`, each kind that cannot be joined, `#` and `&` inside quotes. A headless test adds two lines over a failed one, leaves one out, saves and reads `commands.toml`

## Comments

2026-12-25. Frame 3 of the design. Known and accepted: an alias made in an added line may not work in the lines after it, since a shell reads the whole joined line before it runs any of it. It is not said in the UI.

One step is chosen over one step per line because steps do not share a shell. Its price is a long line in Script.
