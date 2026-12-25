# 04: Gate: measure against grep on real logs

**Type:** HITL (the user picks the logs and decides). **Status:** ready-for-human. **Blocked by:** 03.

The numbers in ADR-0051 are characters of 100 synthetic lines. Before Patterns and Live are built, check that `log_mcp` really saves tokens.

## Logs

Three of the user's own, on their machine: one small, one large (over 1 GB if there is one), one with stack traces. Log text stays local: it goes into no ticket, no commit and no outside token counter unless the user agrees. Record numbers only.

## Tasks, each done with `grep`/`rg` and with `log_mcp`

1. Errors of one MODULE in a time range.
2. One error with its stack trace.
3. What happened around a given time, over two files.
4. How often a message appears, and when it was first and last seen.
5. The 50 newest errors of one MODULE.
6. Errors a minute of each MODULE over the whole log.
7. A log the app has no Log Format for, with a template given in the call.

## Record

- Tokens of requests and answers, how they were counted, and the number of calls.
- The fixed cost: tool descriptions, schemas and instructions, once per session.
- Whether the answer was right. A cheaper wrong answer counts as a loss.
- Speed: time to open the large file (no Index Cache), then the time of each answer, beside the time of the `grep` for it.
- Repeats: how many rows `fold` took out, and whether any of them was needed.

Let `grep` be used well: `cut`, `-c`, `-A`, `tail`, `sort | uniq -c`, not whole lines only.

## Pass

Suggested; the user sets the final numbers before measuring:

- At least 30% fewer tokens over the seven tasks, fixed cost included, with no task answered worse.
- The large file opens in a time the user accepts; once open, an answer is not slower than `grep`.

## Done when

- [ ] Results in `.scratch/log-mcp/measurements.md`.
- [ ] The user decides: go on (ADR-0051 becomes accepted, 05 and 06 start), change the design, or stop (ADR-0051 is closed as rejected; 01, 02 and 07 still stand).

## Comments

**2026-12-25, a first look, not the measurement.** Characters of answers, not tokens, on the synthetic `logs/big-1m.log` (1,000,000 lines, 82 MB) with a template given. No agent took part, no real log, a debug build. It does not close this ticket.

| Question | `log_mcp` | `grep`/`awk` |
|---|---|---|
| Kinds of ERROR | 274 | 1,113 |
| 50 newest errors of one module | 4,026 (2,212 with `fold: similar`) | 5,093 (3,343 with `cut`, no date) |
| ERROR rows by module | 497 | 127 |
| Rows by module and level | 2,070 | 683 |
| Fixed text, once a session | about 5,860 | 0 |

`count` is longer because each group has its first and last time. On this one file, `log_mcp` did not come near 30% fewer. Not tried: stack traces, several files, following a log.
