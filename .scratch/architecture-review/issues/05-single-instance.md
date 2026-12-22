# 05: Two app instances race on the same config files

**Type:** task

**Status:** needs-triage

**Blocked by:** 04 (the config layer is where the lock check belongs)

## Problem

`log_nsh/src/main.rs:14-27` takes no lock. Two processes write `spaces.json` and `devices.json` last-writer-wins, the second MCP server fails to bind, and `disk_sweep` / `index_cache` pruning can delete caches the other process uses.

## What to build

Follow the platform convention (HIG: one app instance; a second launch opens its document in the first):
- A lock file in `config_dir()` taken at start.
- A second launch hands its path to the first (macOS: the app is already single-instance through LaunchServices when opened from Finder, but not from a terminal) and quits; if that is not possible, it opens read-only and says so.
- `LOG_NSH_CONFIG_DIR` keeps working for tests and dev (a separate dir, a separate lock).

- [ ] A second process never writes the first one's config files
- [ ] Caches in use are not swept by another process
