# 01: Order the SSH sections in three groups

**Status:** done — Connection, Network, Device order (4efa7f7f) [code read 2026-12-23, not built or tested]

## What happens

The order is a history of what was added, not the order a user works. Test is below tunnels it does not test; Keepalive and Port forwards stand between Route and Test.

## What to build

`body` order only (same sections, same code), after issues 06–08:

1. Head row: Connect with (one slim row, no big heading).
2. **Connection**: Address (Host first and focused, then User, then a narrow Port), Sign in.
3. **Network**: Route, Keepalive, Port forwards.
4. **Device**: Tags, Agents (+ Source and Remove in Edit).

Port is narrow, default 22, and not marked `*` (it always has a value; the form still refuses 0).

## Notes

- No collapse (add-device-ux/05). The common path must fit the first screen at the card's 85% height.
- Test is not a section any more (07); Name is not in the form (08).
