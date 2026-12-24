# Reconnect a Live Log Space when the network returns

Status: resolved

`nsh_core::element::network()` reports the link (`NetworkKind::None` without one); 0.11 adds live status on Windows, the user's Cloud PC platform. Today a waiting Live file is retried on a timer, or at once when its tab or a line is picked (`can_reconnect`, `waits_to_reconnect`).

## Question
Should a change from no network to a link retry at once? Check first that `network()` updates live on macOS and Windows. It says nothing about a VPN or the SSH host being reachable.

## Comments

2026-12-24: Done; test passes. Retries only lost files and browser errors, never a space waiting on a sign-in or host key. Not tried by unplugging a real network.
