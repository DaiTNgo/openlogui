# 03: Filter and Scope choose columns the same way

**What to build:** the Filter lists every Filterable Column as a folded card, as the Scope does, and "+ Filter by column" with its list goes away. Setting a condition is the same in both panels: open the column's card, press a value. The two stay apart by their words and by what they do (the Scope decides which lines are kept, the Filter narrows only the Focus: ADR-0040), not by how they are pressed.

Both list the same columns in the same order. Today the Scope leaves out a column with too many values and shows Message only once it has a text, so it seems to lack columns the Filter has.

**Blocked by:** 01, 02

**Status:** ready-for-agent

- [ ] The Filter shows a folded card per Filterable Column with no step before it; "+ Filter by column" and its list are gone
- [ ] Both panels list the same columns in the same order, Message last and always there. SOURCE is the exception: in the Filter it shows only while several files are merged, in the Scope it is set in Sources
- [ ] A column with too many values to list is in both panels, dimmed, has no chevron, does not open, and says "over 1000 values" on the card, with the whole reason in its tooltip and when pressed; one that already has a condition can still be opened and cleared
- [ ] The × of a Filter card shows only while its column has a condition, and clears it, with an Undo; the card stays. The Scope's cards have the same ×
- [ ] The keyboard focus stays on the card when its × goes away
- [ ] A condition on a column the Log Format no longer has keeps its card, dimmed in both panels
- [ ] "Focus on …" from a cell opens the column's card in the Filter, as now
- [ ] A Filter kept from before this change opens with its conditions; which columns were added by hand is no longer kept, and an old file that has it still reads
- [ ] The agents' Commands on the Filter still work; the words of the MCP tools, CONTEXT.md and ADR-0005 or ADR-0040 follow where they speak of adding a column
- [ ] With 40 columns the panel scrolls and opens without a visible wait
- [ ] The headless tests that press "+ Filter by column" follow the new way

## Comments

2026-12-24. The user chose cards for every column over keeping the add button. Accepted cost: a log with many columns has a long list.

2026-12-24. Design accepted by the user: https://claude.ai/artifact/KnFh9GAu2x1sDAZZuYPFUH (private to them). The Filter and the Scope show the same cards; see "Filter" and "Filter, empty".
