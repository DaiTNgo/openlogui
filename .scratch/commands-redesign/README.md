# The Commands dock and the Command tab, like the rest of the app (design 2026-12-25)

The Commands dock draws its own frame (a count, a "+", a foot, panels that open inside the list) where Log Spaces and Devices share one. The Command tab gives a script, needed every time, the same weight as options that are almost never touched.
Design: https://claude.ai/artifact/JPxKqE44zjpUcWLhavrWNv (private to the user). Frames 1 to 8; frame 1 is clickable.

Accepted by the user on 2026-12-25: the compact version. New Command asks for Script, Name and Set only; the tab keeps Script and Description; everything else is in ⋯.

| Ticket | What | Blocked by |
|---|---|---|
| 01 | The dock's head and foot, as Devices has them | none |
| 02 | Command Sets as a tree | 01 |
| 03 | New Set and Edit Set are dialogs, a Set's menu is a menu | 02 |
| 04 | New Command asks before it writes | 02 |
| 05 | The tab: Script and Description, the rest in ⋯ | none |
| 06 | Run, Stop and Run again in the tab's head | 05 |
| 07 | One place writes a command (review, before the merge) | none |
| 08 | The command and Set chosen, Stop always there (review, before the merge) | 07 |
| 09 | Each rule once, one value per dialog (review) | 07, 08 |
| 10 | The spec, and why an item is disabled (review, before the merge) | none |

01 to 04 all change `commands/dock.rs`: one after another. 05 and 06 change `commands/tab.rs` and can run beside them.

## Holds for every ticket

- Nothing about how a command is stored, matched or run changes: the `.toml` files, the order Project, named Sets, My commands, the "Run on" choice, asking, and what agents may do stay as `commands-review` settled them.
- Components come from `kit/`, sizes and colors from tokens. What is missing goes in the kit and the Widget Book, not in `commands/`.
- Test only what is related: `terminal_commands` (`commands`, `terminal`, `terminal_flood`, `agent_commands`), `long_names`, and `scripts/check_layout.sh`.
- `openspec/specs/terminal/spec.md` and `CONTEXT.md` (**Terminal Command**, **Command Set**) describe this dock and tab: the ticket that changes a sentence's behavior changes the sentence.
- On 2026-12-25 `commands/tab.rs` had an uncommitted change in the main checkout (`ws::rename_page`, from the Bottom View work): it must be committed before 05 starts from `main`.
- The design was drawn in the One theme, light. Check dark as well.

## Where the design and the code differ (settled here)

- The design says "Delete Set…". It is "Delete Set": it asks nothing and ⌘Z takes it back, as today.
- The design leaves out Devices a Set names that cannot be ticked; ticket 03 says what happens to them.
- Export keeps writing to Downloads.
