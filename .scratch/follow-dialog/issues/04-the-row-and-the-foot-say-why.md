# 04: The row and the foot say why

Status: done
Type: task
Blocked by: none

**What to build:** nothing dimmed without a reason that can be read.

- **Archive rows**, while following: a small "Copy only" tag before the size, in place of the reason that is only in a tooltip. The tooltip stays. With "Copy whole once" the tag goes and the row can be ticked, as now.
- **The foot's left side**, empty today when there is nothing to follow (`footer_sentence` with `n == 0`):

| State | Foot |
|---|---|
| Files, none ticked | Tick a file to follow |
| Same, with Copy | Tick a file to copy |
| A glob with no match | No file matches *.foo |
| Command, empty | Type a command. What it prints is the log. |
| Connecting, listing, or could not list | nothing: the body says it |

With something chosen it is the sentence of today.

- [x] Each state of the table, in a test
- [x] Ticking a file moves neither the buttons nor the height of the foot
- [x] The tag does not move the sizes, and a long file name gives way before it
- [x] The line where the archive reason was the tooltip's alone is gone from the code comment too

**Watch out:** only the sentence is built again as things change; a button built again between press and release loses the press (`footer`).

## Comments

2026-12-26: An archive row has no tick box, only its room. The tooltip stays.
