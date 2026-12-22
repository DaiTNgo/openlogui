# 15: Device layer: 42-method `Remote`, Browser outside it, config re-read, no leases

**Type:** research

**Status:** needs-triage

**Blocked by:** 10 (runtime model decides sync vs async). Related: `.scratch/solid-kiss-refactor/issues/19` (split device).

## Question

- `Remote` has 42 methods; `Router` forwards all of them by hand (`log_nsh/src/device/remote.rs:640-720`). `Router::of` sends `Kind::Browser` to `SshRemote` (`:595`), but browser hubs live in a UI module with a global map (`devices/browser.rs:71`), launch in `device/browser_launch.rs`, follow in `live/browser.rs`. One Device kind over four modules; `FakeRemote` cannot fake Browser; `devices::release` special-cases it (`devices/mod.rs:808`).
- `Store::load()` re-reads the JSON files from disk at 27 call sites, engine paths included (`device/adb.rs:95, 823, 838`); each SSH follow takes its own `ServerStore` snapshot (`device/ssh.rs:767` → `live/remote.rs:54`). Editing a Device while a source reconnects uses the stale snapshot. Maps are keyed by Device name in some places (`AdbRemote.sessions`, browser `HUBS`, `asks`) and by id in others (`RemoteHub.sessions`): renames are fragile.
- Disconnect is decided from UI state (`devices::release`, `devices/mod.rs:800-812`, plus a `RELOADS` counter). Every new user of a connection (Terminal, Commands, MCP) has to be added there by hand.
- Process-global singletons (`static REMOTE` / `set_remote` `device/remote.rs:563`, browser `HUBS`/`RT`, thread-locals `SPACES`, `STOPS`, `SLOTS`) force every `devices_files` test through one `serial()` lock (`tests/devices_files/main.rs:5-12`).

## To find out

1. Capability traits (Files, Exec/Pipe, Follow, Forwards) vs one trait: which Device kinds implement which; where Browser fits.
2. One in-memory Device registry keyed by id, with change notifications, loaded once through 04's config layer.
3. Connection leases: a guard each consumer holds; disconnect when the last drops.
4. An `Engine` context (runtime, registry, hubs) injected instead of globals, so tests run in parallel.

## Answer to give

Under `## Answer`: the target interfaces, the migration order (one kind at a time, app working after each step), follow-up tickets.
