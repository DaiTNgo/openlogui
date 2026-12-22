# 06: Remove the reserved empty slots

**Status:** ready-for-agent

**Blocked by:** 01

**What to build:** Follow slot exists only on a Live tab (none on Static); the line info box is as wide as the mode needs now (`N lines`, `N of M`), not 24 cells; Device `STATE_W` (176 pt) goes. Things that tick each second (Live count, reconnect seconds, Δt) still do not push their neighbours.
- [ ] No 140 pt Follow slot on a Static tab; no 173 pt floor on the line info
- [ ] A Live count ticking (999 → 1,000) moves nothing except what is on its own side of it
- [ ] The Device state text no longer reserves a fixed width

## Comments
