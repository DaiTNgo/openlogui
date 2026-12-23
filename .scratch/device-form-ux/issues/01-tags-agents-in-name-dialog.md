# 01: Add asks Tags and Agents in the name dialog

**What to build:** for every kind of Device, the Add Device form holds only the connection. The "Name this Device" dialog that Add opens has Name, Tags and the "Agents may use this Device" box (off by default, with the line about Allow devices). Focus stays on Name and Enter saves, as now. Device Settings of a saved Device and Rename… do not change.

**Blocked by:** None (needs branch `claude/adb-form-integ` in main first).

**Status:** done — Tags and Agents in the name dialog (67b15a84, test 9631c562) [code read 2026-12-23, not built or tested]

- [ ] Add Device shows no Tags or Agents section, and its index no Device group, for SSH, ADB, Telnet and Browser
- [ ] The name dialog saves the tags and the agents choice with the new Device
- [ ] Back keeps what was typed in the name dialog with the draft
- [ ] Duplicate opens the dialog with the copied tags; the agents box stays off (a copy is never granted to agents)
- [ ] Settings keeps both sections; Rename… has only Name
