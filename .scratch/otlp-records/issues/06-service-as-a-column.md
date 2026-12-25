# 06: Service as a column

**What to build:** a row of an OTLP file has its `service.name` in a Filterable Column, so "only this service" is a Filter or a Scope.

**Blocked by:** 01, and the open question in `../PRD.md`.

**Status:** needs-info

- [ ] The user has said whether Search finds the text of the resource
- [ ] The value comes from the resource the record is under; it is kept with the Filter values, since the row's own text does not have it
- [ ] The column is offered only when a line has a service; off or on at first as `column-visibility` says for a new column
- [ ] Works for lines of one record too
- [ ] Tests: two services in one line; a Scope by service; the column in the Filter's list of values
