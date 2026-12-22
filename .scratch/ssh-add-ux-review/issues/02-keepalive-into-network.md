# 02: Keepalive is a section of two numbers

**Status:** ready-for-human (implemented 2026-12-22; not compiled or tested)

## What to build

Keepalive stays in the Network group, after Route and before Port forwards, as a small part of the group (one heading line "Keepalive", the two fields side by side, the line saying what they make together). Fewer entries in the index: the index lists Route, Keepalive, Port forwards under Network, so it still scrolls to it. The labels name the OpenSSH words in their help (`ServerAliveInterval`, `ServerAliveCountMax`) for users who come from `~/.ssh/config`.
