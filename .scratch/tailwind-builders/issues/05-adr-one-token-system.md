# 05: ADR — one token system, nsh-core's

**What to build:** `docs/adr/NNNN-one-token-system.md`: log_nsh uses `nsh-core`'s builders and `Tokens` for design tokens and builds no parallel layer; lists the exceptions chosen in tickets 03 and 04, each with the reason and what `nsh-core` would need to remove it. Update the header comment of `kit.rs` and `CONTEXT.md` if they describe `pal`/`sp` as the design system.

**Blocked by:** 03, 13

**Status:** needs-triage

- [ ] ADR written with Context / Decision / Considered Options / Consequences, in the format of the existing ADRs
- [ ] Exceptions table (kind, builder or constant, reason)
- [ ] `no_literals` header comment updated to say what it protects now
