# 0049. Selected Filter Values Come First, And The Order Holds While The User Works

## Context

A column's values were listed most frequent first, Custom Values on top (CONTEXT: Filter Value). With a long list, the values the user had ticked were scattered, so the user could not see at a glance what the column was doing. The Filter and the Scope also drew the same list twice, with differences: the Scope had no "Find or add value" field and cut the list at 200 values.

## Decision

**Selected first.** In a column's list the values in a state other than off come first: Show, then Hide, then the rest. A Custom Value that is Show or Hide sits in its group; an off Custom Value stays on top of the rest. Inside a group the order is as before (most frequent first). The group has a small label "Selected · n" (n values, not rows, so the Filter still shows no counts) and a thin line below it. With no value selected there is no label and the list looks as before.

**One list, one scroll.** The label, the selected group and the rest are one scroll area (`COLUMN_VALUES_MAX_H`). Nothing is sticky.

**The order holds while the user works.** The list is sorted when the column opens, when the user types in "Find or add value", and when the Log Space changes. A press on a checkbox does not move its row, so several values near each other can be ticked one after the other. Values that arrive in Live are added at the end and counts that change do not reorder; the next sort puts them in place.

**Search.** While the user types, only values that match are listed, with the selected ones of those first. A selected value that does not match is not shown.

**The Filter and the Scope are the same list.** One component draws it; only the state it reads and writes differs (Filter: Bottom View, Scope: Main View). The Scope gets the search field and loses the 200 cut. The Scope's block of conditions already set goes away: the selected group of each column answers what is set.

## Consequences

- CONTEXT's "listed most frequent first" changes to this rule.
- ADR-0024 is unchanged: the Value State and how a row passes stay as they are.
- A selected value moves up only on the next sort, so after a press the user can see a ticked row in the middle of the list until the column is opened again.
- With every accordion closed, the Scope no longer shows a summary of its conditions.
- Builds on `.scratch/signal-placement/issues/03`: keeping the order needs the column list to be keyed on names, not on counts.
