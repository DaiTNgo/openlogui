# 07: The Device Shell tried by hand on real Devices

**Status:** ready-for-human

**Blocked by:** 02, 03, 04, 05, 06, 14, 15, 16, 17

## What to do

- [ ] A Linux Device with oh-my-zsh or powerlevel10k: open, `exit`, go to another tab and back, Files follows `cd`.
- [ ] An Android device over USB and over Wi-Fi: `exit`, unplug and plug back.
- [ ] `vim`, `less`, `htop`, `sudo`; go to another tab, and to Settings, and back while `vim` runs.
- [ ] Typing Vietnamese with an input method.
- [ ] Close the tab while connecting, and while a Sign-in Prompt waits.
- [ ] Windows 11 Cloud PC: open, resize, reconnect.
- [ ] `docker exec -it … bash` and `lxc exec` (or `pct enter`): typing, colors, ⌃C and a resize work inside, `exit` comes back to the Device's own shell, and Vietnamese shows right.
- [ ] Enter after `exit`, and after the network was off long enough for the retries to run out, once with `vim` open.
- [ ] Close the tab while a build runs, inside `docker exec`, and at the prompt: only the first two ask.
- [ ] Paste three lines into `sh` and into zsh: only `sh` asks. Copy and Paste from the menu, on macOS and on the Cloud PC.
- [ ] Once 12 and 13 are in: `ls` of a file name with decomposed accents; a box of `dialog` or `mc`.
- [ ] The wheel in `less` and `vim`, on macOS and Windows: no bounce, and 3 lines a notch feel right.

## Known limits, not faults

Do not open tickets for these; write down only what differs from this list.

- **Inside a container** (also `sudo -i`, `su`, `tmux`, a nested `ssh`) Files does not follow `cd`: the app asks for the folder of the login shell on the Device. Files, upload and download are always the Device's own, never the container's.
- After a lost connection the new Shell is on the Device, not in the container.
- **No mouse** in `vim`, `htop` or `tmux`: nsh-base's Terminal does not have the mouse modes. The user chose on 2026-12-24 to note it only.
- **A line longer than the window** is copied with a line break at each wrap (20), and past 10,000 lines the selection may slide while output comes in (21). Not done, by choice.

Write the results under `## Comments` with the date and OS; each fault gets a ticket.
