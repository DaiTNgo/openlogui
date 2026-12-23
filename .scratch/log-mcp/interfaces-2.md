# Interfaces of 05, 06 and 08 (built at the same time)

Four agents, one branch each from `claude/log-mcp-2`. Each keeps to its own files, so the merge is small. Read ADR-0051, the ticket and `crates/log_mcp/src/` first. Nobody compiles: write carefully against the real signatures (read them, do not guess).

`Log::view() -> Result<View, String>` (`crates/log_mcp/src/logs.rs`) gives the rows now: `View { space: Arc<Space>, fields, notes }`. Every query works on a `View`.

## M: move (ticket 06, "Move")

`crates/log_nsh/src/live/held/` becomes `log_core::live_space` (folder `crates/log_core/src/live_space/`), same names, everything the other crates need `pub`:
`LiveSpace` (`new(name, Limits)`, `add(LiveFile)`, `load_order`, `pump() -> bool`, `build(buckets, labels) -> Option<Arc<Space>>`, `plan`, `prepare`, `commit`, `files`, `format`, `apply_format`), `LiveFile` (`new(name, device, Follow, SourceHandle, IndexOptions, window)`, `next_seq`, `dropped`, `held`, `needs_sign_in`, `status_label`), `Limits`, `Prepared`, `Plan`, `Top`, `Lost`, `backoff`, `LINES_PER_PUMP`.
`log_nsh::live::held` stays as a thin re-export (as `files/reading.rs` does), with what is the window's. `LOCAL_DEVICE` moves with it; `log_nsh` re-exports it. The build probe of `diagnostics::probe` becomes a hook or a counter in `log_core` (see `log_core::space::probe`).

## F: follow and wait (ticket 06, "Tool" and "Cursor")

New `crates/log_mcp/src/follow.rs`, on `log_core::live_space` as above (it is not there on your branch):

```rust
pub struct Follower { .. }
impl Follower {
    /// Pumps `live` on a thread of its own until dropped or `stop`ped.
    pub fn start(live: LiveSpace, notes: Vec<String>) -> Arc<Follower>;
    /// The rows held now; `notes` given at start are in it, and a lost connection.
    pub fn view(&self) -> View;
    /// The cursor after the newest line held now.
    pub fn cursor(&self) -> String;
    pub fn stop(&self);
}
/// Blocking, off the async threads. `stop` is set when the call is cancelled.
pub fn wait(f: &Follower, cursor: &str, pick: &Pick, page: &Page, timeout: Duration, stop: &AtomicBool) -> Result<String, String>;
```

`Log` gets a second kind that holds an `Arc<Follower>`; `Log::view()` answers from it. `open` takes `follow`; closing the log or the client going stops the thread. A `LiveSpace` in Received order.

## P: patterns (ticket 05)

New `crates/log_mcp/src/patterns.rs`: the tool `patterns`, and `Pick.pattern: Option<u64>` for `read` and `search`. Works on `&View`. What `focus/patterns.rs` has that both need (`sources_of`, `own_time`, `read_since`) moves to `log_core::pattern`; the tab keeps its state.
An id must stay good for later calls on the same open log: the scan is kept in the `Log`. On a followed log, the scan is of the view it was made from; make it again when the rows changed and say so.

## D: Devices (ticket 08)

New `crates/log_mcp/src/devices.rs`, on `log_core::live_space` and `Follower::start` as above:

```rust
pub struct Devices { .. }   // Router/clients + the permission gate, read from disk at each connection
impl Devices {
    pub fn new() -> Devices;                       // with `--devices` only
    pub fn with_remote(r: Arc<dyn Remote>, ..) -> Devices;   // tests
    pub fn open(&self, ask: &DeviceAsk) -> Result<Follower's Arc, String>;
    pub fn list(&self, device: Option<&str>, dir: Option<&str>, limit: usize) -> Result<String, String>;
}
```

Decided: **saved passwords are never read.** macOS guards each Keychain item by the program that made it, so another binary would raise a dialog nobody is there to answer. Use an empty in-memory `SecretStore`, sign in with keys and ssh-agent only, and say so in the refusal. Write this in the ticket.

## Shared files

- `tools.rs`, `logs.rs`, `lib.rs`, `main.rs`, `tests/stdio.rs`: add your lines only, do not reorder or reformat others'. New tests go in a new file: `tests/{follow,patterns,devices}.rs`.
- The 6,000 character limit counts all tools together, now 3,750. Budget: `patterns` 500, `follow` and `wait` 700, `list` and `device` 700. Keep it short; the limit stays.
- Not yours: `.scratch/log-mcp/README.md`, ADR-0051 (tell the integrator what should change).
