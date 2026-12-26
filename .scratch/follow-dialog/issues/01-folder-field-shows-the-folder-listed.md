# 01: The Folder field shows the folder that is listed

Status: done
Type: bug
Blocked by: none

**Now:** with `phungthi:` typed, the list shows the Device's start folder (`Device::home`: the folder of its first Default Log, else `/var/log/`), but Options shows `/` in Folder. A name typed in the field beside it then makes `phungthi:/syslog`, a file in the wrong folder. With only `phungthi` typed, Folder is empty.

**Cause:** `dir_for` reads an empty path as `Device::home`; `typed_parts` reads it as `/`, and gives nothing for a Device alone (`live/picker.rs`).

**What to build:** Folder shows the folder listed, and a file name or glob typed beside it is looked for there. One function answers "which folder" for both.

- [x] `phungthi:` and `phungthi` show `/var/log/` in Folder when that is what is listed
- [x] A Device whose first Default Log is `/srv/api/app.log` shows `/srv/api/`
- [x] `*.log` typed in the file field gives `phungthi:/var/log/*.log`
- [x] A path typed in full shows as before; `phungthi:/` still shows `/`
- [x] A test in `tests/devices_files/open_picker.rs`

**Watch out:** opening Options must not change what is typed. `phungthi` alone ticks the Default Logs; a path does not.

Ticket 05 removes this row. Do this one anyway if 05 does not follow at once.

## Comments

2026-12-26: The row is gone with 05, done in the same change. What it asked for holds in the head's field: empty, it shows the folder listed; a name or a glob with no `/` at its start is looked for there (`device_head::placed`). Test: `open_picker_device_head`.
