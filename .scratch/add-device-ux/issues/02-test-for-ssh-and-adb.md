# 02: No Test for SSH and ADB

**Status:** done — Test for SSH and ADB (cdc2fc0c), now in the foot (028fc133); the "Add runs Test first?" question is closed by ssh-add-ux-review/10 (Test stays optional) [code read 2026-12-23, not built or tested]

## What happens

The Browser form has a Test button (connects, checks the browser, counts tabs, reads nothing). SSH and ADB have none, in the dialog or in Settings. The only way to know an address, user, key or Jump Server is right is to Add, find the row, double-click, wait for the Shell, read the error, then go back to Settings. A first-time host key question also appears only then.

## What to build

A "Test" row for SSH and ADB, same place and same note line as the Browser's, using the draft (saved or not):

- SSH: reach the host (through the chosen Jump Server), show the host key fingerprint and ask to trust it as Connect does, sign in with the chosen way (asking a passphrase/password if needed, not stored), run nothing, disconnect. The note says which step failed: "No answer from 10.0.0.5:22", "Host key refused", "Signed in as pi".
- ADB: `adb -s <serial> get-state` or `adb connect host:port` then get-state; note "Pixel 7 · device", "unauthorized: accept the prompt on the phone", "offline".

Test never saves. Question for the user: should Add run Test first when the form was never tested (and offer "Add anyway" on failure), or stay as it is?
