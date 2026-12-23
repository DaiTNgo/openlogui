# 03: "Device asks more questions" is shouted louder than Sign in

**Status:** needs-triage — still a switch with a two-sentence warn line when on; switch vs fourth Sign in way not decided [code read 2026-12-23, not built or tested]

## What happens

A switch with a two-line warn-coloured sentence ("never reconnects by itself…") sits under Sign in and is the first thing seen for a Password device. It is a rare setting (one-time codes) and a consequence, not a choice about how to sign in.

## What to build

- Make "Keyboard-interactive / one-time code" a fourth way in the Sign in segments (Agent · Key file · Password · Asks me), so the choice is one control, not a method plus a switch. Needs a decision: a method that can be combined with Password (PuTTY, Termius list them as separate methods) vs an exclusive segment. Follow Termius: separate rows, both allowed.
- Interim, if the user keeps the switch: a plain switch row under Sign in whose one line is hint colour, not warn colour ("Device asks one-time codes after sign in"). The mockup (2026-12-21) shows it as a link "turn on"; decide between switch and fourth way.
- Show the "never reconnects" line only when it is on, in hint colour, not warn: it is the expected result, not a danger.
