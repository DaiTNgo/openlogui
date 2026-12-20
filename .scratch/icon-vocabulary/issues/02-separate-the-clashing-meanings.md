# 02: Give each clashing meaning its own icon

Parent: `.scratch/icon-vocabulary/PRD.md`

**Status:** needs-triage

**Blocked by:** 01.

**What to build:** Apply the vocabulary of the PRD to the clashes of its sections A, B and C. Draw each new icon in the 16×16 stroked style of `ic`, check it at `ICON_XS`, `ICON_SM` and `ICON`, and look at it in the nsh preview on a light and a dark theme (the Cloud PC has no GPU, so keep paths simple).

Assignments:

- Log Space gets its own icon (stacked sheets); `FOLDER` stays only for folders.
- Commands dock gets a new icon; the sliders become `OPTIONS` and are used by the picker's Options; Command Palette gets its own icon (not ⌘).
- Telnet keeps the window with a prompt; Files follows the Shell's folder gets a new one. SSH gets `ic::SSH`, so `DEVICES` is only the category.
- Eye = Watch only. Scope panel gets a new icon; Show hidden files gets a new one.
- Symlink keeps `LINK`; Switch to Wi-Fi gets a new icon.
- The command editor's "Result" toggle stops using `PLAY`.
- Live strips: `TOP` for "older lines left / Extended / Generation", `LOAD_MORE` for the button, a Break icon that is not a chevron.
- Export gets an icon that cannot be read as Upload.
- Place / Move menu gets an icon that is not a maximize sign; "Back to the Bottom View" and the Device tab's Files/Transfers dock stop looking like `RIGHT_DOCK`.
- Back/Forward: one pair for the picker and Files.
- Hiding a group in a dock header stops using `CLOSE` (it hides, it does not close).

- [ ] After this ticket the allow-list of ticket 01's uniqueness test is empty.
- [ ] Every row of the PRD's "Change" column that says new, renamed or "not X" is done or has a note in this file saying why it was left.
- [ ] Tooltips and labels of the changed buttons are unchanged; test ids are unchanged.
- [ ] A preview image of the whole set, grouped like the registry, is added next to this file.
- [ ] Run only the tests of the screens touched.
