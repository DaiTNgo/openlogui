# 0056. One Tab Is A Preview

## Context

A press on a row of the left dock opened a tab that stayed. Looking through ten logs left ten tabs, and the ones worked in were lost among them. VS Code, Zed and Sublime Text show what is only looked at in one tab that the next one replaces.

## Decision

The user's tab strip has at most one **Preview Tab**, wherever it was opened from; its name is in italics. A press on a row of a Static Log Space, or of a file in one, shows it there. The next one takes its place, at the same spot. Every other tab is kept.

- **What keeps it**: a double click on the row or the tab, Keep Tab, a drag, or work in it. Work is anything that changes the view or the Log Space: Filter, Time Range, Search, a Focus Tab, a Bookmark, a Marker, a Highlight Rule, columns, the format, a rename. Scrolling, selecting, copying and opening a dock is looking.
- **One Effect decides what is work** (`shell::keep_worked`), by comparing what the view and the Log Space hold. An action does not say so itself, so a new one cannot be forgotten. What is put back when a tab shows is not work: the Effect takes the state anew then.
- **A Live Log Space opens kept.** Closing its last tab stops it, so a replace would stop it unseen.
- **Open Files, a drop, Recent Opens and the Command Palette open kept tabs**: they name one thing to open. The dock is where one looks around.
- **The last press wins.** A log still being read when another row is pressed does not show.
- **It comes back as the Preview Tab** after a restart.

## Rejected

- **Ask before a replace** that would lose a Search: the tab is kept instead, and nothing is asked.
- **A setting to switch it off**: a double click is the way to a tab that stays.
- **A Preview Tab for each kind** (logs, Devices, Commands): several tabs in italics, each replaced by its own kind only, is a rule to learn.

## Consequences

- A log replaced lets its lines go, as a closed tab does. Going back to it reads it again, where a tab left open would have been a Warm Tab.
- What the user can change in a view must be in `Work` (`shell/keep_worked.rs`), or it does not keep the tab.
- Devices and Commands still open kept tabs; they join the same Preview Tab later (`.scratch/preview-tab/issues/03`, `04`).
