# 04: Sign in with ssh-agent nests three levels

**Status:** done (2026-12-23)

## What happens

Agent → "Agent" segments (system agent, 1Password, Pageant, Other…) → Socket → "Use only this key" → a hint. For the common case (system agent) the user needs none of it, yet it takes the room of the Key file field and the 73 pt reserved note (add-device-ux/04).

## What to build

- The common case is one line: "Uses the system ssh-agent" (or the detected one), with a "Change…" text button that shows the Agent segments, Socket and Use only this key in place. Closed by default; open when any of them is not the default or an error names it.
- Needs a decision: this hides part of a section, which the user ruled out for whole sections (add-device-ux/05). Alternative that hides nothing: keep it open and shorten the hint to one line.

## Decision (2026-12-23)

No disclosure: Agent segments and Use only this key stay shown. The hint is one line, "Empty: the app tries every key the agent holds."
