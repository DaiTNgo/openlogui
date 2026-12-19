# 0045. SSH Route And Port Forwards Follow The SSH Tools; A Proxy Command Is The Second Exception To ADR-0039

> **Status: accepted (2026-12-19).** Decided with the OpenSpec change `ssh-route-and-tunnels`. Replaces the line "`ProxyCommand` … not supported" of [ADR-0010](0010-ssh-config-import-agent-and-keyboard-interactive.md) and [ADR-0009](0009-embedded-ssh-client.md); adds a second exception to [ADR-0039](0039-the-app-runs-on-this-computer-only-what-the-user-types-into-a-log-terminal.md).

## Context

The SSH form has less than the tools users come from (MobaXterm, PuTTY, SecureCRT, Xshell, Termius, Tabby, WindTerm). A user behind a company proxy, or whose server is reached through `ProxyCommand`, cannot connect. A user who needs a tunnel next to their logs opens another tool. On 2026-12-19 the user decided that the SSH settings follow the way those tools configure them, ProxyCommand included.

## Decision

**A Device has one Route:** Direct, Jump Server, Proxy (SOCKS5, SOCKS4 or HTTP CONNECT) or Proxy command. A chain is made by a Jump Server's own Route.

**A Proxy command is run on this computer each time its Device connects**, as OpenSSH's `ProxyCommand` (`%h %p %r %n %%`); its stdin/stdout carry the SSH connection. This is the **second exception** to ADR-0039's "the app runs on this computer only what the user types into a Log Terminal". The first is the Log Terminal itself. The command is written by the user for this purpose, in the form or by ticking it at import; it is part of the connection like the network; the Device row and tab say "via command".

**Agents never trigger it.** The MCP server does not connect, reconnect or test a Device whose route chain (its own or any Jump Server's) has a Proxy command, even with "Allow devices"; agents never set or change a Route. This keeps ADR-0039's "agents do not run saved commands". Nothing connects at app start (ADR-0027), so nothing runs a Proxy command by itself at start.

**Port forwards are rules on an SSH Device** (Local, Remote, Dynamic), each with its own switch. A rule that is on keeps its Device connected without a log open. All rules are off when the app starts.

## Reasons

- Users of the tools above expect these settings; the alternative is another tool beside the app.
- A Proxy command is no wider than the Log Terminal: the user types it, and it runs as them.
- Rules off at start and no agent path keep "nothing runs by itself" true where it matters.

## Considered Options

- **Keep refusing ProxyCommand**: the user decided otherwise.
- **Ask before every run**: a reconnect loop would ask over and over; PuTTY does not.
- **No reconnect for such Devices**: breaks the daily corporate-gateway case.
- **Tunnels only made by the Devices that need them**: rejected, the user wants the tools' model.
- **Auto-start rules with the app**: it would connect, and maybe run a command, with nobody asking. A later switch can be decided alone.

## Consequences

- `servers.json` gets `route` and `forwards`; `jump_server_id` is still written for one version; the old file is kept as `servers.v2.json` before the first new route or forward is written.
- `~/.ssh/config` import maps `ProxyCommand` (row not ticked, command shown), `ServerAliveInterval`, `ServerAliveCountMax`, `LocalForward`, `RemoteForward`, `DynamicForward`.
- Out of scope: X11 and agent forwarding, Mosh, `Match`, tunnels made for ADB or Browser Devices (ADR-0033).
