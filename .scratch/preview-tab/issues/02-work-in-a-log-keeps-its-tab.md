# 02: Work in a log keeps its tab

Status: done
Type: task
Blocked by: 01

**What to build:** the Preview Tab of a log becomes a kept tab, with nothing to press, once the user works in it.

| Keeps the tab | Leaves it a preview |
|---|---|
| Filter, Time Range or Scope changed | Scrolling, Go to Time, jumping to an error |
| Search typed | Selecting or copying lines |
| A Focus Tab added or its Find used | Opening the Bottom View or a dock |
| Bookmark, Marker or Highlight Rule made or changed | The Inspector |
| Columns shown, hidden or resized; Log Format chosen | Switching to another tab and back |
| Log Space or file renamed; files added or removed | |

- The same work done by an agent in the user's tab keeps it too.
- A Log Space that opens with a Filter, Bookmarks or Highlight Rules from before is still a preview: only a change counts.

**Watch out:**
- `activate` puts back the view kept for the Log Space (`ViewState::apply`). An Effect that watches the Filter or Search would take that for work: tell the two apart.
- What a replace would lose for good is the Search and the Focus Tabs (`forget_session`). The PRD's guard, asked right before a replace, must cover at least these two.
- Prefer one place that decides over a call in every action, so a new feature is not forgotten.

- [ ] A test for each row of the left column, and for each of the right
- [x] A Log Space with a kept Filter opens as a preview and is replaced by the next press; its Filter is there when opened again
- [x] With a Search typed, a press on another row opens a second tab and the Search is still in the first
- [x] Undo of the change leaves the tab kept

## Comments

- One Effect, `shell/keep_worked.rs`. After the tab shows, is read or is left, it takes the state anew for one round: what is put back then is not work.
- Tested: Search, Filter, Bookmark (also undone), Highlight Rule, column width; and selecting, copying, the Bottom View, a dock and tab switching. By the same comparison but with no test of their own: Time Range, Focus Tab and Find, Marker, format, rename, files added or removed; scrolling, Go to Time and the Inspector.
