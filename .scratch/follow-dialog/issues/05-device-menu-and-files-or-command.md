# 05: A Device menu and Files / Command at the head

Status: done
Type: task
Blocked by: 02, 04

**What to build:** what is typed in one string today is three controls once a Device is chosen.

```
Files, Options open
[← Back] [phungthi ▾] [Files|Command] [/var/log/                 ]  1 ticked
  Pinned on phungthi
  [x] /var/log/syslog                                             pin
  /var/log/
  [ ] lastlog                                            292 B    pin
  [x] syslog                                            1.2 MB    pin
      syslog.2.gz                          Copy only    126 KB
  ------------------------------------------------------------------
  Read        [Follow live | Copy whole once]
  Start from  [Newest lines | Last 1h | Last 24h | A time…]
  Add to      [New Log Space | phungthi 4 (Live)]
  Name        [phungthi          ]
  ------------------------------------------------------------------
  Follow syslog from the newest lines in …         [Options] [Follow]

Command
[← Back] [phungthi ▾] [Files|Command] [$ Command to run on phungthi  ]
  Examples
  journalctl -f                  System log
  docker logs -f <container>     A container
  kubectl logs -f <pod>          A Kubernetes pod
  ------------------------------------------------------------------
  Add to      [New Log Space | phungthi 4 (Live)]
  Name        [phungthi          ]
  ------------------------------------------------------------------
  Type a command. What it prints is the log.       [Options] [Follow]
```

- **Device menu**: the Devices of `followable`, and the one chosen. Another Device keeps the path or the command.
- **The field** holds the path or the command alone. `prod-2:/srv/`, `prod-2$ …` or a path of this computer, typed or pasted, still works: its parts go to their controls. The start list and this computer's files keep the field of today.
- **The switch** keeps the text of each side while the dialog is open. Command puts the caret in the field.
- **An example** pressed fills the field and does not run; a `<part>` to fill in is selected.
- **Options**: Devices, Folder · files and "Run a command instead…" go; "Into" becomes "Add to"; a Live Log Space says "(Live)". With Copy, "Also copy rotated files" stands where Start from is, as now.
- **The foot** no longer names the Device: the head does.
- **A new server** (`user@host`, not saved yet) keeps the field of today and its "new server" note until it is a Device.
- **An ADB Device**: the switch says Logcat / Command, with no field under Logcat.

- [ ] Choosing a Device with nothing typed lists its start folder and ticks what is pinned, as `phungthi` alone does today
- [ ] Typing over, pasting and Back work with both old forms; Recent opens the right side
- [ ] Switching to Command and back loses neither text nor ticks
- [ ] Nothing in the head moves as files are ticked or the Device connects; a long Device name is cut with a tooltip
- [ ] The head fits at the largest text scale (`text_fits`)
- [ ] Every control is reached and used with the keyboard, and named
- [ ] Tests in `open_picker`, `copy_one_file`, `live`, `live_starting_time`, `live_rotated_files` and `live_two_devices_drop` that press `pk-…` ids follow

**Watch out:**
- `w.pk.q()` stays the one source of truth: the controls show parts of it and write it whole. Two copies would drift, and `install`, `targets`, `go`, Back and Recent all read it.
- `phungthi` alone and `phungthi:` differ: only the first ticks the pinned files.
- `device_chips` is also used by `live/edit.rs`; it stays.
- Read `docs/design-system.md` first; use the kit's menu, segments and field.

## Comments

2026-12-26: In `live/open_picker/device_head.rs`. Differences from the text above: on a Device the "N ticked" count is gone (the foot names the files, and the field needs the room); a path of this computer typed in the head's field is the Device's (`/var/log` cannot be told apart), so Back leads there; a Device's name typed alone stays in the field until its `:` or `$`, as it may be the start of a longer name. Seen in the app with a fake server, on macOS. Not tried: an ADB Device by eye, the largest text scale, Windows.
